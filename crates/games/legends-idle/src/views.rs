//! Read-only view models for the Legends Idle screens.

use crate::advice::mission_label;
use crate::catalog::*;
use crate::gear::GearPlan;
use crate::hunt::{HuntPlan, ObservedRate, ZoneFit};
use crate::model::{ChampionModel, Modifiers, Target};
use crate::outlook::Outlook;
use crate::state::*;
use crate::talents::TalentPlan;
use idle_core::{ActivitySession, AdvisorContext, Millis};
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
    pub gear_seen_at: Option<Millis>,
    /// The game changed this champion's items after they were last read.
    pub gear_outdated: bool,
    /// By item instance: does it stay, or is it on its way out?
    pub outlooks: BTreeMap<String, Outlook>,
    /// Items of the champion's build that drop where it can hunt and are still missing.
    pub chase: Vec<TargetItem>,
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

/// What a champion earned in the last 24 hours, as far as the app saw.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DayTotal {
    pub champion_id: String,
    pub hours: f64,
    pub xp: f64,
    pub levels: u32,
}

const DAY_MS: Millis = 86_400_000;

fn last_day(player: &Player, sessions: &[ActivitySession], now: Millis) -> Vec<DayTotal> {
    let from = now - DAY_MS;
    player
        .team
        .iter()
        .filter_map(|member| {
            let mut total = DayTotal {
                champion_id: member.champion_id.clone(),
                ..Default::default()
            };
            let mut lowest = member.level;
            let mine = crate::pace::without_overlap(sessions)
                .filter(|s| s.actor_id == member.champion_id && s.last_at > from);
            for s in mine {
                // A hunt that started before counts only for the part inside the window.
                let inside = (s.last_at - s.started_at.max(from)) as f64;
                let share = inside / (s.last_at - s.started_at).max(1) as f64;
                total.hours += s.hours() * share;
                total.xp += s.metrics.get("xp").copied().unwrap_or(0.0) * share;
                let level = s.context.get("level").and_then(|l| l.as_u64());
                // The level is only known at the end of a hunt that crossed the limit.
                if let Some(level) = level.filter(|_| s.started_at >= from) {
                    lowest = lowest.min(level as u32);
                }
            }
            total.levels = member.level - lowest;
            (total.hours > 0.0).then_some(total)
        })
        .collect()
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
    pub day: Vec<DayTotal>,
    pub knowledge_ready: bool,
}

pub fn overview(
    context: &AdvisorContext,
    catalog: &Catalog,
    player: &Player,
    hunts: &[HuntPlan],
) -> Overview {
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
            let outlooks = player.worn(&id).filter_map(|item| {
                let outlook = crate::outlook::of(catalog, player, &id, item)?;
                Some((item.id.clone(), outlook))
            });
            let chase = if team.is_some() {
                chase(catalog, player, &id)
            } else {
                vec![]
            };
            ChampionSummary {
                level: player.level(&id),
                outlooks: outlooks.collect(),
                chase,
                gear_outdated: player.outdated.contains(&id),
                gear_seen_at: player.seen.get(&format!("worn:{id}")).copied(),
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
        day: last_day(player, &context.sessions, context.now),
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

/// Missing pieces of the build that already drop in open zones. A copy of letter A or better, or
/// one already worn, counts as found.
fn chase(catalog: &Catalog, player: &Player, champion: &str) -> Vec<TargetItem> {
    let mut wanted: Vec<String> = vec![];
    for id in crate::inventory::path_items(catalog, player, champion) {
        if !wanted.iter().any(|w| w == id) {
            wanted.push(id.to_owned());
        }
    }
    let mut out = target_items(catalog, player, champion, &wanted);
    out.retain(|t| !t.zones.is_empty() && t.owned.as_ref().is_none_or(|i| i.quality_index() < 3));
    out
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
