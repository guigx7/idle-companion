//! Gear Advisor: one global allocation of real item instances across champions.

use crate::catalog::Catalog;
use crate::model::*;
use crate::state::{Item, Player};
use idle_core::Goals;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

/// The game itself only suggests a replacement from +3 %.
pub const MIN_REPLACEMENT_GAIN: f64 = 0.03;
/// A better copy of the worn item loses nothing, so the game suggests it below 3 % too
/// (`/sistemas/cacada`). The floor only avoids noise.
const MIN_SAME_ITEM_GAIN: f64 = 0.005;
/// Product heuristic, see `docs/legends-idle/formula-coverage.md`.
const MIN_GAIN_LOSING_EFFECT: f64 = 0.10;
const GEAR_SLOTS: usize = 6;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GearSwap {
    pub add: Item,
    pub remove: Option<Item>,
    /// Champion the item must be taken from first. Only inactive champions are ever asked.
    pub taken_from: Option<String>,
    pub gain: f64,
    pub damage_change: f64,
    pub endurance_change: f64,
    /// Effects that exist but are not part of the numbers.
    pub unevaluated: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GearPlan {
    pub champion_id: String,
    pub objective: String,
    pub level: u32,
    pub current: Vec<Item>,
    pub proposed: Vec<Item>,
    pub swaps: Vec<GearSwap>,
    pub damage_change: f64,
    pub endurance_change: f64,
    pub derived_stats: bool,
    pub calibrated: bool,
}

struct Seat<'a> {
    id: String,
    objective: String,
    weight: f64,
    model: ChampionModel<'a>,
    stats: crate::catalog::Stats,
    items: Vec<Item>,
    /// The list of worn items is old: no change may be suggested.
    frozen: bool,
}

fn change(before: f64, after: f64) -> f64 {
    if before > 0.0 {
        after / before - 1.0
    } else {
        0.0
    }
}

/// Greedy global assignment: at each round the most valuable single change across all champions is
/// applied and its item leaves the pool, so an instance can never be promised twice. The result is
/// a good heuristic, not a proven optimum.
pub fn plan(
    catalog: &Catalog,
    player: &Player,
    goals: &Goals,
    champions: &[String],
    objective: Option<&str>,
) -> Vec<GearPlan> {
    let mut seats: Vec<Seat> = champions
        .iter()
        .filter_map(|id| {
            let zone = player
                .team
                .iter()
                .find(|m| &m.champion_id == id)
                .and_then(|m| m.zone_id.as_deref().or(m.last_zone.as_deref()));
            let target = Target::of_zone(zone.and_then(|z| catalog.zone(z)));
            let model = ChampionModel::build(catalog, player, id, target)?;
            Some(Seat {
                objective: objective.unwrap_or(goals.objective_for(id)).to_owned(),
                weight: if goals.priority_actors.contains(id) {
                    1.5
                } else {
                    1.0
                },
                stats: model.base.clone(),
                items: player.worn(id).cloned().collect(),
                frozen: !player.knows_gear(id),
                id: id.clone(),
                model,
            })
        })
        .collect();

    let mut pool: BTreeMap<String, Item> = player
        .items
        .iter()
        .filter(|i| i.is_gear())
        .filter(|i| match &i.worn_by {
            None => true,
            Some(owner) => {
                !champions.contains(owner)
                    && !player.is_active(owner)
                    && !goals.priority_actors.contains(owner)
            }
        })
        .map(|i| (i.id.clone(), i.clone()))
        .collect();

    let max_rounds = seats.len() * (GEAR_SLOTS + 1) * 2;
    for _ in 0..max_rounds {
        // (weighted gain, seat, item to add, index removed)
        let mut best: Option<(f64, usize, String, Option<usize>)> = None;
        for (s, seat) in seats.iter().enumerate().filter(|(_, s)| !s.frozen) {
            let before = seat.model.evaluate(&seat.stats, &Modifiers::default());
            for item in pool.values() {
                if !can_wear(item, seat.model.level) {
                    continue;
                }
                for slot in open_choices(&seat.items, item) {
                    let removed = slot.map(|i| &seat.items[i]);
                    // Legendary effects are real but unmodelled: never trade one down blindly.
                    if removed.is_some_and(|r| r.tier == "legendary" && item.tier != "legendary") {
                        continue;
                    }
                    let stats = seat.model.swap(&seat.stats, removed, Some(item));
                    let after = seat.model.evaluate(&stats, &Modifiers::default());
                    let gain = score(before, after, &seat.objective);
                    let required = required_gain(catalog, removed, item);
                    if gain < required {
                        continue;
                    }
                    let weighted = gain * seat.weight;
                    if best.as_ref().is_none_or(|(g, ..)| weighted > *g) {
                        best = Some((weighted, s, item.id.clone(), slot));
                    }
                }
            }
        }
        let Some((_, s, item_id, slot)) = best else {
            break;
        };
        let Some(item) = pool.remove(&item_id) else {
            break;
        };
        let seat = &mut seats[s];
        let removed = slot.map(|i| seat.items.remove(i));
        seat.stats = seat.model.swap(&seat.stats, removed.as_ref(), Some(&item));
        seat.items.push(item);
        if let Some(old) = removed {
            pool.insert(old.id.clone(), old); // another champion may use it
        }
    }

    seats
        .into_iter()
        .map(|seat| summarize(catalog, player, seat))
        .collect()
}

/// How strict to be when looking for someone who would use an item.
#[derive(Clone, Copy, PartialEq)]
pub enum Fit {
    /// Good enough to recommend the swap today.
    Now,
    /// Same bar, for champions still below the item's level.
    Later,
    /// Better on attributes alone, ignoring the effect that would be lost.
    Attributes,
}

/// Champion that gains the most by wearing an item on top of the proposed sets.
pub fn best_upgrade(
    catalog: &Catalog,
    player: &Player,
    plans: &[GearPlan],
    item: &Item,
    fit: Fit,
) -> Option<(String, f64)> {
    let mut best: Option<(String, f64)> = None;
    for plan in plans {
        let Some(band) = item.band() else { continue };
        if (band > plan.level) != (fit == Fit::Later) {
            continue;
        }
        let Some(model) =
            ChampionModel::build(catalog, player, &plan.champion_id, Target::default())
        else {
            continue;
        };
        let has = |list: &[Item], id: &str| list.iter().any(|i| i.id == id);
        let mut stats = model.base.clone();
        for old in plan.current.iter().filter(|i| !has(&plan.proposed, &i.id)) {
            stats = model.swap(&stats, Some(old), None);
        }
        for new in plan.proposed.iter().filter(|i| !has(&plan.current, &i.id)) {
            stats = model.swap(&stats, None, Some(new));
        }
        let before = model.evaluate(&stats, &Modifiers::default());
        for slot in open_choices(&plan.proposed, item) {
            let removed = slot.map(|i| &plan.proposed[i]);
            if removed.is_some_and(|r| r.tier == "legendary" && item.tier != "legendary") {
                continue;
            }
            let after = model.evaluate(
                &model.swap(&stats, removed, Some(item)),
                &Modifiers::default(),
            );
            let gain = score(before, after, &plan.objective);
            let required = match fit {
                Fit::Attributes => MIN_REPLACEMENT_GAIN,
                _ => required_gain(catalog, removed, item),
            };
            if gain >= required && best.as_ref().is_none_or(|(_, g)| gain > *g) {
                best = Some((plan.champion_id.clone(), gain));
            }
        }
    }
    best
}

/// Losing an effect the calculator cannot see needs a gain large enough to outweigh the doubt.
fn required_gain(catalog: &Catalog, removed: Option<&Item>, added: &Item) -> f64 {
    let effects = |i: &Item| {
        catalog
            .items
            .get(&i.item_id)
            .map(|d| d.special.as_slice())
            .unwrap_or_default()
    };
    match removed {
        None => 1e-6,
        Some(old) if old.item_id == added.item_id => MIN_SAME_ITEM_GAIN,
        Some(old) if effects(old).iter().any(|e| !effects(added).contains(e)) => {
            MIN_GAIN_LOSING_EFFECT
        }
        Some(_) => MIN_REPLACEMENT_GAIN,
    }
}

fn can_wear(item: &Item, level: u32) -> bool {
    // Bands start at 1; items without a known band are only suggested to whoever already has them.
    item.band().is_some_and(|band| band <= level)
        || (item.worn_by.is_some() && item.band().is_none())
}

/// Slots the item may take: an empty one, or each legal replacement.
fn open_choices(worn: &[Item], item: &Item) -> Vec<Option<usize>> {
    // Two copies of the same definition cannot be worn together.
    if let Some(same) = worn.iter().position(|w| w.item_id == item.item_id) {
        return vec![Some(same)];
    }
    let peers: Vec<usize> = (0..worn.len())
        .filter(|i| worn[*i].is_boots() == item.is_boots())
        .collect();
    let limit = if item.is_boots() { 1 } else { GEAR_SLOTS };
    if peers.len() < limit {
        vec![None]
    } else {
        peers.into_iter().map(Some).collect()
    }
}

fn summarize(catalog: &Catalog, player: &Player, seat: Seat) -> GearPlan {
    let current: Vec<Item> = player.worn(&seat.id).cloned().collect();
    let kept: BTreeSet<&str> = seat.items.iter().map(|i| i.id.as_str()).collect();
    let was: BTreeSet<&str> = current.iter().map(|i| i.id.as_str()).collect();
    let mut leaving: Vec<Item> = current
        .iter()
        .filter(|i| !kept.contains(i.id.as_str()))
        .cloned()
        .collect();
    let arriving: Vec<Item> = seat
        .items
        .iter()
        .filter(|i| !was.contains(i.id.as_str()))
        .cloned()
        .collect();

    // Pair each arrival with what it replaces: same definition, then same slot kind.
    let mut swaps = vec![];
    let mut stats = seat.model.base.clone();
    for add in arriving {
        let pair = leaving
            .iter()
            .position(|r| r.item_id == add.item_id)
            .or_else(|| leaving.iter().position(|r| r.is_boots() == add.is_boots()));
        let peers = current
            .iter()
            .filter(|i| i.is_boots() == add.is_boots())
            .count();
        let limit = if add.is_boots() { 1 } else { GEAR_SLOTS };
        let remove = pair
            .filter(|_| peers >= limit || pair.is_some_and(|p| leaving[p].item_id == add.item_id))
            .map(|i| leaving.remove(i));
        let before = seat.model.evaluate(&stats, &Modifiers::default());
        stats = seat.model.swap(&stats, remove.as_ref(), Some(&add));
        let after = seat.model.evaluate(&stats, &Modifiers::default());
        let mut unevaluated = vec![];
        for (verb, item) in [("ganha", Some(&add)), ("perde", remove.as_ref())] {
            if let Some(def) = item.and_then(|i| catalog.items.get(&i.item_id)) {
                unevaluated.extend(def.special.iter().map(|s| format!("{verb}: {s}")));
                unevaluated.extend(def.other_stats.iter().map(|s| format!("{verb}: {s}")));
            }
        }
        swaps.push(GearSwap {
            taken_from: add.worn_by.clone(),
            gain: score(before, after, &seat.objective),
            damage_change: change(before.damage, after.damage),
            endurance_change: change(before.endurance, after.endurance),
            unevaluated,
            add,
            remove,
        });
    }
    let (first, last) = (
        seat.model.baseline(),
        seat.model.evaluate(&seat.stats, &Modifiers::default()),
    );
    GearPlan {
        champion_id: seat.id,
        objective: seat.objective,
        level: seat.model.level,
        proposed: seat.items,
        current,
        swaps,
        damage_change: change(first.damage, last.damage),
        endurance_change: change(first.endurance, last.endurance),
        derived_stats: seat.model.derived,
        calibrated: seat.model.calibrated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ItemDefinition;

    #[test]
    fn giving_up_an_unknown_effect_needs_a_larger_gain() {
        let mut catalog = Catalog::default();
        for (id, special) in [("boots", vec![]), ("path", vec!["Caminho".to_owned()])] {
            let definition = ItemDefinition {
                id: id.into(),
                special,
                ..Default::default()
            };
            catalog.items.insert(id.into(), definition);
        }
        let item = |id: &str| Item {
            item_id: id.into(),
            ..Default::default()
        };
        let (plain, special) = (item("boots"), item("path"));
        let required = |old, new| required_gain(&catalog, old, new);
        assert_eq!(required(Some(&special), &plain), MIN_GAIN_LOSING_EFFECT);
        assert_eq!(required(Some(&plain), &special), MIN_REPLACEMENT_GAIN);
        assert_eq!(required(Some(&special), &special), MIN_SAME_ITEM_GAIN);
        assert!(required(None, &plain) < MIN_REPLACEMENT_GAIN);
    }
}
