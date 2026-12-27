//! Ornn Advisor: what to do with real items, gold and materials. Never spends beyond the budget,
//! never assumes a random outcome, and says so when saving is better.

use crate::catalog::*;
use crate::formulas::*;
use crate::gear::{Fit, GearPlan, best_upgrade};
use crate::model::*;
use crate::state::{Item, Player};
use idle_core::Goals;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

/// Below this gain, refining is not worth interrupting the player.
const MIN_REFINE_GAIN: f64 = 0.002;
/// Last refine level without the risk of going backwards.
const SAFE_REFINE: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CraftKind {
    Merge,
    Refine,
    Raise,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EssenceNeed {
    pub quality: String,
    pub expected: f64,
    pub worst: Option<u32>,
    /// `None` while the player has not informed the stock.
    pub have: Option<u32>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CraftOption {
    pub kind: CraftKind,
    pub champion_id: Option<String>,
    pub items: Vec<Item>,
    pub from: String,
    pub to: String,
    /// Chance of the next attempt.
    pub chance: f64,
    /// Chance of at least one success using every copy. Same as `chance` for a single try.
    pub overall_chance: f64,
    pub expected_attempts: f64,
    pub expected_gold: f64,
    /// `None`: failures may cost levels, so there is no upper bound.
    pub worst_gold: Option<f64>,
    pub essence: Option<EssenceNeed>,
    /// Estimated gain for the champion if it works.
    pub gain: Option<f64>,
    pub risks: Vec<String>,
    pub blockers: Vec<String>,
    /// Position in the suggested order, when it fits the budget.
    pub order: Option<u32>,
    /// Gold left after this step in the worst case.
    pub gold_after: Option<f64>,
}

/// Essence of one letter that refining the team's gear to +6 is expected to take.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EssenceGoal {
    pub needed: u32,
    pub have: u32,
    /// Estimated gain per essence spent.
    pub gain_each: f64,
}

impl EssenceGoal {
    pub fn missing(&self) -> u32 {
        self.needed.saturating_sub(self.have)
    }
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CraftPlan {
    pub gold: Option<f64>,
    pub reserved: f64,
    pub spendable: f64,
    pub essence: Option<BTreeMap<String, u32>>,
    /// By letter. Empty while the stock is unknown.
    pub goals: BTreeMap<String, EssenceGoal>,
    pub options: Vec<CraftOption>,
    /// Shown when nothing is worth doing now.
    pub hold_reason: Option<String>,
}

/// Common exclusions for operations that consume items — `/sistemas/craft`.
fn consumable(item: &Item) -> bool {
    meltable(item) && item.refine == 0 && item.refine_fails == 0
}

/// `/sistemas/craft#derreter`: refined items melt too, and give one more essence per level.
pub fn meltable(item: &Item) -> bool {
    item.is_gear()
        && item.worn_by.is_none()
        && !item.locked
        && !item.bought
        && item.sockets == 0
        && item.band_raised.unwrap_or(0) <= item.band_born.unwrap_or(0)
        && item.quality != "SSS"
}

/// Copies that can be merged: same definition, letter and band. Certain merges come in threes;
/// risky ones stay together, because a failure costs one copy and the others can try again.
pub fn merge_groups(
    items: &[Item],
    reserved: &BTreeSet<String>,
    chances: &[f64],
) -> Vec<Vec<Item>> {
    let mut groups: BTreeMap<(String, usize, Option<u32>), Vec<Item>> = BTreeMap::new();
    for item in items
        .iter()
        .filter(|i| consumable(i) && !reserved.contains(&i.id) && i.band().is_some())
    {
        groups
            .entry((item.item_id.clone(), item.quality_index(), item.band()))
            .or_default()
            .push(item.clone());
    }
    groups
        .into_iter()
        .flat_map(|((_, quality, _), group)| {
            let certain = chances.get(quality).is_some_and(|c| *c >= 1.0);
            if group.len() < 3 {
                vec![]
            } else if certain {
                let threes = group.as_chunks::<3>().0.iter();
                threes.map(|three| three.to_vec()).collect()
            } else {
                vec![group]
            }
        })
        .collect()
}

/// The same item one letter above, as it would come out of a merge.
fn promoted(rules: &CraftRules, item: &Item) -> Item {
    let quality = item.quality_index();
    let mut out = item.clone();
    out.id = format!("merged:{}", item.id);
    out.quality = QUALITIES[quality + 1].into();
    for (key, value) in &mut out.stats {
        *value *=
            item_stat(rules, key, 1.0, quality + 1, 0) / item_stat(rules, key, 1.0, quality, 0);
    }
    out
}

fn merge_option(
    catalog: &Catalog,
    rules: &CraftRules,
    player: &Player,
    gear: &[GearPlan],
    essence: &BTreeMap<String, EssenceGoal>,
    group: Vec<Item>,
) -> CraftOption {
    let sample = &group[0];
    let quality = sample.quality_index();
    let chance = rules.merge_chance.get(quality).copied().unwrap_or(0.0);
    let tries = if chance < 1.0 {
        group.len() as i32 - 2
    } else {
        1
    };
    let overall_chance = 1.0 - (1.0 - chance).powi(tries);
    let upgrade = best_upgrade(catalog, player, gear, &promoted(rules, sample), Fit::Now);
    let mut risks = vec![];
    let mut blockers = vec![];
    if chance < 1.0 {
        risks.push("Cada falha custa 1 cópia. As outras podem tentar de novo.".into());
    }
    if sample.tier == "legendary" {
        risks.push("São lendários: confira antes de confirmar.".into());
    }
    let to = QUALITIES[quality + 1];
    match &upgrade {
        None => blockers.push(format!("Nem a letra {to} melhoraria alguém do time.")),
        Some((_, gain)) => {
            // Copies consumed per try: three on success, one on failure.
            let merging = chance * gain / (1.0 + 2.0 * chance);
            let letter = QUALITIES[essence_quality(quality)];
            let melting = essence
                .get(letter)
                .filter(|g| g.missing() > 0)
                .map_or(0.0, |g| {
                    g.gain_each * f64::from(melt_yield(&sample.tier, 0).unwrap_or(0))
                });
            if melting > merging {
                blockers.push(format!(
                    "Com {:.0}% de chance, as cópias rendem mais como essência {letter}.",
                    chance * 100.0
                ));
            }
        }
    }
    CraftOption {
        kind: CraftKind::Merge,
        champion_id: upgrade.as_ref().map(|(id, _)| id.clone()),
        from: QUALITIES[quality].into(),
        to: to.into(),
        items: group,
        chance,
        overall_chance,
        expected_attempts: if chance > 0.0 {
            overall_chance / chance
        } else {
            0.0
        },
        expected_gold: 0.0,
        worst_gold: Some(0.0),
        essence: None,
        gain: upgrade.map(|(_, gain)| gain),
        risks,
        blockers,
        order: None,
        gold_after: None,
    }
}

/// Essence worth having: what takes the team's lasting gear to +6, best gain per gold first, while
/// the gold allows. Basic items are left out because they are meant to be replaced.
fn essence_goals(
    catalog: &Catalog,
    rules: &CraftRules,
    player: &Player,
    gear: &[GearPlan],
    stock: &BTreeMap<String, u32>,
    spendable: f64,
) -> BTreeMap<String, EssenceGoal> {
    // (gain, attempts, gold, letter)
    let mut wishes: Vec<(f64, f64, f64, &str)> = vec![];
    for plan in gear {
        let Some(model) =
            ChampionModel::build(catalog, player, &plan.champion_id, Target::default())
        else {
            continue;
        };
        for item in plan
            .proposed
            .iter()
            .filter(|i| i.refine < SAFE_REFINE && i.tier != "basic")
        {
            let quality = item.quality_index();
            let odds = refine_odds(rules, quality, item.refine, SAFE_REFINE, item.refine_fails);
            let Some(odds) = odds else { continue };
            let gain = refine_gain_for(rules, &model, plan, item, SAFE_REFINE);
            if gain >= MIN_REFINE_GAIN {
                let letter = QUALITIES[essence_quality(quality)];
                wishes.push((gain, odds.expected_attempts, odds.expected_gold, letter));
            }
        }
    }
    wishes.sort_by(|a, b| (b.0 / b.2).total_cmp(&(a.0 / a.2)));
    let mut left = spendable;
    let mut sums: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for (gain, attempts, gold, letter) in wishes {
        if gold > left {
            continue;
        }
        left -= gold;
        let sum = sums.entry(letter).or_default();
        sum.0 += gain;
        sum.1 += attempts;
    }
    sums.into_iter()
        .map(|(letter, (gain, attempts))| {
            let goal = EssenceGoal {
                needed: attempts.ceil() as u32,
                have: stock.get(letter).copied().unwrap_or(0),
                gain_each: gain / attempts,
            };
            (letter.to_owned(), goal)
        })
        .collect()
}

pub fn plan(
    catalog: &Catalog,
    player: &Player,
    goals: &Goals,
    gear: &[GearPlan],
    reserved_items: &BTreeSet<String>,
) -> CraftPlan {
    let Some(rules) = &catalog.rules else {
        return CraftPlan {
            hold_reason: Some("Sincronize a base de conhecimento para liberar o Ornn.".into()),
            ..Default::default()
        };
    };
    let reserved = goals.reserves.get("gold").copied().unwrap_or(0.0).max(0.0);
    let gold = player.account.gold;
    let spendable = (gold.unwrap_or(0.0) - reserved).max(0.0);
    let essence = player.materials.as_ref().map(|m| m.essence.clone());
    let mut options = vec![];

    let essence_goals = essence.as_ref().map_or_else(BTreeMap::new, |stock| {
        essence_goals(catalog, rules, player, gear, stock, spendable)
    });
    // Without champions to compare, nothing can be called useless.
    if !gear.is_empty() {
        for group in merge_groups(&player.items, reserved_items, &rules.merge_chance) {
            options.push(merge_option(
                catalog,
                rules,
                player,
                gear,
                &essence_goals,
                group,
            ));
        }
    }

    for champion in gear {
        let Some(model) =
            ChampionModel::build(catalog, player, &champion.champion_id, Target::default())
        else {
            continue;
        };
        for item in champion.proposed.iter().filter(|i| i.refine < 10) {
            options.extend(refine_option(
                rules,
                &model,
                champion,
                item,
                essence.as_ref(),
                spendable,
            ));
            options.extend(raise_option(catalog, rules, player, &model, champion, item));
        }
    }

    // Safe merges first, then the most gain per unit of gold at risk.
    let efficiency = |o: &CraftOption| {
        o.gain.unwrap_or(0.0) / o.worst_gold.unwrap_or(o.expected_gold * 2.0).max(1.0)
    };
    options.sort_by(|a, b| {
        let safe = |o: &CraftOption| o.kind == CraftKind::Merge && o.chance >= 1.0;
        safe(b)
            .cmp(&safe(a))
            .then(a.blockers.len().cmp(&b.blockers.len()))
            .then(efficiency(b).total_cmp(&efficiency(a)))
            .then_with(|| a.items[0].id.cmp(&b.items[0].id))
    });

    // Reserve gold and essence step by step, always for the worst case.
    let mut left = spendable;
    let mut stock = essence.clone().unwrap_or_default();
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut order = 0;
    for option in &mut options {
        let conflict = option.items.iter().any(|i| used.contains(&i.id));
        let bounded = option
            .worst_gold
            .filter(|_| option.blockers.is_empty() && !conflict);
        let Some(cost) = bounded.filter(|c| *c <= left) else {
            continue;
        };
        if let Some(need) = &option.essence {
            let have = stock.entry(need.quality.clone()).or_default();
            let Some(worst) = need.worst.filter(|w| w <= have) else {
                continue;
            };
            *have -= worst;
        }
        left -= cost;
        order += 1;
        option.order = Some(order);
        option.gold_after = gold.map(|_| left + reserved);
        used.extend(option.items.iter().map(|i| i.id.clone()));
    }

    let hold_reason = (order == 0).then(|| {
        if gold.is_none() {
            "O ouro da conta ainda não foi observado.".to_owned()
        } else if essence.is_none() && options.iter().any(|o| o.kind == CraftKind::Refine) {
            "Abra a mochila no jogo (tecla I) para o app ler suas essências e saber se vale refinar.".to_owned()
        } else if options.iter().any(|o| o.kind == CraftKind::Refine) {
            "Guarde os recursos: nenhuma melhoria cabe no orçamento no pior caso.".to_owned()
        } else {
            "Guarde os recursos: nenhuma operação traz ganho relevante agora.".to_owned()
        }
    });
    CraftPlan {
        gold,
        reserved,
        spendable,
        essence,
        goals: essence_goals,
        options,
        hold_reason,
    }
}

fn refined(rules: &CraftRules, item: &Item, to: u8) -> Item {
    // Scale what the instance has today, so gems and mana flow are only approximated upwards.
    let quality = item.quality_index();
    let mut out = item.clone();
    out.refine = to;
    for (key, value) in &mut out.stats {
        let now = item_stat(rules, key, 1.0, quality, item.refine);
        let then = item_stat(rules, key, 1.0, quality, to);
        *value *= then / now;
    }
    out
}

/// Estimated gain of taking an item of the proposed set to a refine level.
fn refine_gain_for(
    rules: &CraftRules,
    model: &ChampionModel,
    plan: &GearPlan,
    item: &Item,
    to: u8,
) -> f64 {
    let next = refined(rules, item, to);
    let worn = plan.current.iter().any(|i| i.id == item.id);
    let with = |remove: Option<&Item>, add: Option<&Item>| {
        model.evaluate(&model.swap(&model.base, remove, add), &Modifiers::default())
    };
    let (before, after) = if worn {
        (model.baseline(), with(Some(item), Some(&next)))
    } else {
        (with(None, Some(item)), with(None, Some(&next)))
    };
    score(before, after, &plan.objective)
}

fn refine_option(
    rules: &CraftRules,
    model: &ChampionModel,
    plan: &GearPlan,
    item: &Item,
    essence: Option<&BTreeMap<String, u32>>,
    spendable: f64,
) -> Option<CraftOption> {
    let quality = item.quality_index();
    // Ranked by: worth doing, affordable, gain per gold at risk.
    type Ranked = ((bool, bool), f64, u8, f64, RefineOdds);
    let mut best: Option<Ranked> = None;
    for to in item.refine + 1..=(item.refine + 3).min(10) {
        let odds = refine_odds(rules, quality, item.refine, to, item.refine_fails)?;
        let gain = refine_gain_for(rules, model, plan, item, to);
        let efficiency = gain / odds.worst_gold.unwrap_or(odds.expected_gold * 2.0);
        let fits = odds.worst_gold.unwrap_or(odds.expected_gold) <= spendable;
        let rank = (gain >= MIN_REFINE_GAIN, fits);
        if best
            .as_ref()
            .is_none_or(|(r, e, ..)| rank > *r || rank == *r && efficiency > *e)
        {
            best = Some((rank, efficiency, to, gain, odds));
        }
    }
    let ((worthwhile, _), _, to, gain, odds) = best?;
    let letter = QUALITIES[essence_quality(quality)];
    let have = essence.map(|e| e.get(letter).copied().unwrap_or(0));
    let mut risks = vec![];
    let mut blockers = vec![];
    if odds.worst_gold.is_none() {
        risks.push("A partir de +7, cada falha tira 1 nível e não há tentativa certa.".into());
    }
    if let Some(band) = item.band() {
        let until = band_full_until(band);
        if model.level + 5 >= until {
            risks.push(format!(
                "O item perde força depois do nível {until} (o campeão está no {}).",
                model.level
            ));
        }
    }
    if item.tier == "basic" {
        risks.push("É um item básico: um épico ou lendário deve substituí-lo.".into());
    }
    if !worthwhile {
        blockers.push("O ganho é pequeno demais para gastar agora.".into());
    }
    match (have, odds.worst_attempts) {
        (None, _) => blockers.push(format!(
            "Falta ler suas essências {letter}: abra a mochila no jogo."
        )),
        (Some(have), Some(worst)) if have < worst => {
            blockers.push(format!(
                "Faltam essências {letter}: tem {have}, pode gastar até {worst}."
            ));
        }
        _ => {}
    }
    if odds.worst_gold.unwrap_or(odds.expected_gold) > spendable {
        blockers.push("Não cabe no orçamento no pior caso.".into());
    }
    Some(CraftOption {
        kind: CraftKind::Refine,
        champion_id: Some(plan.champion_id.clone()),
        items: vec![item.clone()],
        from: format!("+{}", item.refine),
        to: format!("+{to}"),
        chance: odds.first_chance,
        overall_chance: odds.first_chance,
        expected_attempts: odds.expected_attempts,
        expected_gold: odds.expected_gold,
        worst_gold: odds.worst_gold,
        essence: Some(EssenceNeed {
            quality: letter.into(),
            expected: odds.expected_attempts,
            worst: odds.worst_attempts,
            have,
        }),
        gain: Some(gain),
        risks,
        blockers,
        order: None,
        gold_after: None,
    })
}

/// Raising a band never fails, but it only matters for S or better items that aged.
fn raise_option(
    catalog: &Catalog,
    rules: &CraftRules,
    player: &Player,
    model: &ChampionModel,
    plan: &GearPlan,
    item: &Item,
) -> Option<CraftOption> {
    let quality = item.quality_index();
    let band = item.band()?;
    if quality < 4 || model.level <= band_full_until(band) {
        return None;
    }
    let (target, _) = rules
        .raise_gold
        .iter()
        .find(|(b, _)| *b > band && *b <= model.level)?;
    let gold = raise_gold(rules, quality, *target)?;
    let mut next = item.clone();
    next.band_raised = Some(*target);
    let gain = score(
        model.baseline(),
        model.evaluate(
            &model.swap(&model.base, Some(item), Some(&next)),
            &Modifiers::default(),
        ),
        &plan.objective,
    );
    let needed = quality - 3;
    let fodder: Vec<&Item> = player
        .items
        .iter()
        .filter(|i| i.item_id == item.item_id && consumable(i) && i.band() >= Some(*target))
        .take(needed)
        .collect();
    let mut blockers = vec![];
    if fodder.len() < needed {
        let name = catalog
            .items
            .get(&item.item_id)
            .map_or(&item.name, |d| &d.name);
        blockers.push(format!(
            "Precisa de {needed} {name} da faixa {target} ou maior; você tem {}.",
            fodder.len()
        ));
    }
    let mut items = vec![item.clone()];
    items.extend(fodder.into_iter().cloned());
    Some(CraftOption {
        kind: CraftKind::Raise,
        champion_id: Some(plan.champion_id.clone()),
        items,
        from: format!("faixa {band}"),
        to: format!("faixa {target}"),
        chance: 1.0,
        overall_chance: 1.0,
        expected_attempts: 1.0,
        expected_gold: gold,
        worst_gold: Some(gold),
        essence: None,
        gain: Some(gain),
        risks: vec![],
        blockers,
        order: None,
        gold_after: None,
    })
}
