//! Read-only view models for the Legends Idle screens.

use crate::advice::mission_label;
use crate::catalog::*;
use crate::gear::GearPlan;
use crate::hunt::{HuntPlan, ObservedRate, ZoneFit};
use crate::model::{ChampionModel, Modifiers, Target};
use crate::state::*;
use crate::talents::TalentPlan;
use idle_core::{ActivitySession, Millis};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// Names for every id a screen may show.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Names {
    pub champions: BTreeMap<String, String>,
    pub zones: BTreeMap<String, String>,
}

impl Names {
    pub fn of(catalog: &Catalog) -> Self {
        Self {
            champions: catalog
                .champions
                .values()
                .map(|c| (c.id.clone(), c.name.clone()))
                .collect(),
            zones: catalog
                .zones
                .iter()
                .map(|z| (z.id.clone(), z.name.clone()))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChampionSummary {
    pub id: String,
    pub level: u32,
    pub power: Option<f64>,
    /// Present only while the champion is in the active team.
    pub team: Option<TeamMember>,
    pub free_points: Option<u32>,
    pub stats: Option<Stats>,
    pub tree: Option<TreeState>,
    pub worn: Vec<Item>,
    pub rate: Option<ObservedRate>,
    pub hours_to_level: Option<f64>,
    #[ts(type = "number | null")]
    pub stats_seen_at: Option<Millis>,
    #[ts(type = "number | null")]
    pub seen_at: Option<Millis>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissionView {
    pub label: String,
    pub mission: Mission,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Overview {
    pub names: Names,
    pub account: Account,
    /// `None` until the bag is read.
    pub potions: Option<u32>,
    pub champions: Vec<ChampionSummary>,
    pub missions: Vec<MissionView>,
    pub knowledge_ready: bool,
}

pub fn overview(catalog: &Catalog, player: &Player, hunts: &[HuntPlan]) -> Overview {
    let mut ids: Vec<String> = player.team.iter().map(|m| m.champion_id.clone()).collect();
    let mut rest: Vec<String> = player
        .roster
        .keys()
        .chain(player.champions.keys())
        .filter(|id| !ids.contains(id))
        .cloned()
        .collect();
    rest.sort_by_key(|id| (std::cmp::Reverse(player.level(id)), id.clone()));
    rest.dedup();
    ids.extend(rest);
    let champions = ids
        .into_iter()
        .map(|id| {
            let state = player.champions.get(&id);
            let team = player.team.iter().find(|m| m.champion_id == id).cloned();
            let hunt = hunts.iter().find(|h| h.champion_id == id);
            ChampionSummary {
                level: player.level(&id),
                power: player
                    .roster
                    .get(&id)
                    .map(|r| r.power)
                    .or(state.and_then(|s| s.power)),
                free_points: state.and_then(|s| s.tree.as_ref()).map(TreeState::free),
                stats: state.and_then(|s| s.stats.clone()),
                tree: state.and_then(|s| s.tree.clone()),
                worn: player.worn(&id).cloned().collect(),
                rate: hunt.and_then(|h| h.zones.iter().find(|z| z.current)?.observed.clone()),
                hours_to_level: hunt.and_then(|h| h.hours_to_level),
                stats_seen_at: player.seen.get(&format!("champion:{id}")).copied(),
                seen_at: player
                    .seen
                    .get(if team.is_some() { "team" } else { "roster" })
                    .copied(),
                team,
                id,
            }
        })
        .collect();
    Overview {
        names: Names::of(catalog),
        account: player.account.clone(),
        potions: player
            .seen
            .contains_key("inventory")
            .then(|| player.potions()),
        champions,
        missions: player
            .missions
            .iter()
            .map(|m| MissionView {
                label: mission_label(catalog, m),
                mission: m.clone(),
            })
            .collect(),
        knowledge_ready: catalog.rules.is_some(),
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BuildParams {
    pub champion_id: String,
    pub objective: Option<String>,
    pub horizon: u32,
    pub path: Option<usize>,
}

/// An item of the target set, which may not be owned.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TargetItem {
    pub id: String,
    pub name: String,
    pub url: String,
    pub first_band: u32,
    pub special: Vec<String>,
    pub owned: Option<Item>,
    /// Open zones that drop it, best equipment rate first. Empty when none is open yet.
    pub zones: Vec<String>,
    pub first_zone: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildView {
    pub names: Names,
    pub gear: Option<GearPlan>,
    pub talents: Option<TalentPlan>,
    pub tree: Option<Tree>,
    pub target: Vec<TargetItem>,
}

pub fn target_items(
    catalog: &Catalog,
    player: &Player,
    champion: &str,
    wanted: &[String],
) -> Vec<TargetItem> {
    let level = player.level(champion);
    wanted
        .iter()
        .filter_map(|id| catalog.items.get(id))
        .map(|def| {
            let owned = player
                .items
                .iter()
                .filter(|i| i.item_id == def.id)
                .filter(|i| i.worn_by.is_none() || i.worn_by.as_deref() == Some(champion))
                .max_by_key(|i| (i.quality_index(), i.refine, i.band()))
                .cloned();
            let mut zones: Vec<&Zone> = catalog
                .zones
                .iter()
                .filter(|z| def.zones.contains(&z.id))
                .collect();
            let first_zone = zones.first().map(|z| z.id.clone());
            zones.retain(|z| z.opens_at <= level);
            zones.sort_by(|a, b| {
                let rate = |z: &Zone| z.kills_per_item.map_or(f64::MAX, |k| k.0);
                rate(a).total_cmp(&rate(b))
            });
            TargetItem {
                id: def.id.clone(),
                name: def.name.clone(),
                url: format!("{}/itens/{}", crate::wiki::BASE, def.slug),
                first_band: def.first_band,
                special: def.special.clone(),
                owned,
                zones: zones.into_iter().take(3).map(|z| z.id.clone()).collect(),
                first_zone,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionView {
    pub session: ActivitySession,
    pub hours: f64,
    pub xp_per_hour: Option<f64>,
    pub gold_per_hour: Option<f64>,
    pub kills_per_hour: Option<f64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HuntView {
    pub names: Names,
    pub plans: Vec<HuntPlan>,
    pub sessions: Vec<SessionView>,
}

pub fn session_view(session: &ActivitySession) -> SessionView {
    SessionView {
        hours: session.hours(),
        xp_per_hour: session.per_hour("xp"),
        gold_per_hour: session.per_hour("gold"),
        kills_per_hour: session.per_hour("kills"),
        session: session.clone(),
    }
}

/// Keeps screens useful: everything open plus the next locked zone.
pub fn trim_zones(plans: &mut [HuntPlan]) {
    for plan in plans {
        let mut locked = 0;
        plan.zones.retain(|z| {
            if z.fit == ZoneFit::Locked {
                locked += 1;
                locked <= 2
            } else {
                true
            }
        });
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationParams {
    pub champion_id: String,
    #[serde(default)]
    pub history: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareParams {
    pub champion_id: String,
    pub left: String,
    pub right: String,
}

/// Replacing `left` by `right` on a champion.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Comparison {
    pub level: u32,
    pub damage_change: Option<f64>,
    pub endurance_change: Option<f64>,
    /// Effects that exist but are not part of the numbers.
    pub unevaluated: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn compare(catalog: &Catalog, player: &Player, p: &CompareParams) -> Option<Comparison> {
    let find = |id: &str| player.items.iter().find(|i| i.id == id && i.is_gear());
    let (left, right) = (find(&p.left)?, find(&p.right)?);
    let level = player.level(&p.champion_id);
    let mut unevaluated = vec![];
    let mut warnings = vec![];
    for item in [left, right] {
        if let Some(def) = catalog.items.get(&item.item_id) {
            unevaluated.extend(def.special.iter().map(|s| format!("{}: {s}", item.name)));
        }
        if let Some(band) = item.band().filter(|b| *b > level) {
            warnings.push(format!("{} só pode ser usado no nível {band}.", item.name));
        }
        if !item.stats_observed {
            warnings.push(format!("Atributos de {} calculados pela wiki.", item.name));
        }
    }
    let model = ChampionModel::build(catalog, player, &p.champion_id, Target::default());
    let change = model.map(|m| {
        let with = |item| m.evaluate(&m.swap(&m.base, None, Some(item)), &Modifiers::default());
        // Take whichever of the two is worn out of the base, so both start from the same sheet.
        let worn = [left, right]
            .into_iter()
            .find(|i| i.worn_by.as_deref() == Some(p.champion_id.as_str()));
        let (a, b) = match worn {
            Some(worn) => {
                let bare = m.swap(&m.base, Some(worn), None);
                let on = |item| m.evaluate(&m.swap(&bare, None, Some(item)), &Modifiers::default());
                (on(left), on(right))
            }
            None => (with(left), with(right)),
        };
        (
            b.damage / a.damage.max(1e-9) - 1.0,
            b.endurance / a.endurance.max(1e-9) - 1.0,
        )
    });
    Some(Comparison {
        level,
        damage_change: change.map(|c| c.0),
        endurance_change: change.map(|c| c.1),
        unevaluated,
        warnings,
    })
}
