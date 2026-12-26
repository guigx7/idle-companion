//! Ornn Advisor: what to do with real items, gold and materials. Never spends beyond the budget,
//! never assumes a random outcome, and says so when saving is better.

use crate::catalog::*;
use crate::formulas::*;
use crate::gear::GearPlan;
use crate::model::*;
use crate::state::{Item, Player};
use idle_core::Goals;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

/// Below this gain, refining is not worth interrupting the player.
const MIN_REFINE_GAIN: f64 = 0.002;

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

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CraftPlan {
    pub gold: Option<f64>,
    pub reserved: f64,
    pub spendable: f64,
    pub essence: Option<BTreeMap<String, u32>>,
    pub options: Vec<CraftOption>,
    /// Shown when nothing is worth doing now.
    pub hold_reason: Option<String>,
}

/// Common exclusions for operations that consume items — `/sistemas/craft`.
fn consumable(item: &Item) -> bool {
    item.is_gear()
        && item.worn_by.is_none()
        && !item.locked
        && !item.bought
        && item.refine == 0
        && item.refine_fails == 0
        && item.sockets == 0
        && item.band_raised.unwrap_or(0) <= item.band_born.unwrap_or(0)
        && item.quality != "SSS"
}

pub fn meltable(item: &Item) -> bool {
    consumable(item) && item.tier != "legendary" && item.quality_index() < 3
}

/// Groups of three identical definitions and qualities, lowest bands first.
pub fn merge_groups(items: &[Item], reserved: &BTreeSet<String>) -> Vec<Vec<Item>> {
    let mut groups: BTreeMap<(String, usize), Vec<Item>> = BTreeMap::new();
    for item in items
        .iter()
        .filter(|i| consumable(i) && !reserved.contains(&i.id) && i.band().is_some())
    {
        groups
            .entry((item.item_id.clone(), item.quality_index()))
            .or_default()
            .push(item.clone());
    }
    groups
        .into_values()
        .flat_map(|mut group| {
            group.sort_by_key(|i| (i.band(), i.id.clone()));
            group
                .as_chunks::<3>()
                .0
                .iter()
                .map(|three| three.to_vec())
                .collect::<Vec<_>>()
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

    for group in merge_groups(&player.items, reserved_items) {
        let quality = group[0].quality_index();
        let chance = rules.merge_chance.get(quality).copied().unwrap_or(0.0);
        let mut risks = vec![];
        if chance < 1.0 {
            risks.push("Se falhar, você perde 1 dos 3 itens.".into());
        }
        let bands: BTreeSet<_> = group.iter().map(Item::band).collect();
        if bands.len() > 1 {
            risks.push("Faixas misturadas: o resultado sai na menor delas.".into());
        }
        if group[0].tier == "legendary" {
            risks.push("São lendários: confira antes de confirmar.".into());
        }
        options.push(CraftOption {
            kind: CraftKind::Merge,
            champion_id: None,
            from: QUALITIES[quality].into(),
            to: QUALITIES[quality + 1].into(),
            items: group,
            chance,
            expected_attempts: 1.0,
            expected_gold: 0.0,
            worst_gold: Some(0.0),
            essence: None,
            gain: None,
            risks,
            blockers: vec![],
            order: None,
            gold_after: None,
        });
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
        let safe = option.kind != CraftKind::Merge || option.chance >= 1.0;
        let Some(cost) = bounded.filter(|c| safe && *c <= left) else {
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

fn refine_option(
    rules: &CraftRules,
    model: &ChampionModel,
    plan: &GearPlan,
    item: &Item,
    essence: Option<&BTreeMap<String, u32>>,
    spendable: f64,
) -> Option<CraftOption> {
    let quality = item.quality_index();
    let before = model.baseline();
    let worn = plan.current.iter().any(|i| i.id == item.id);
    // Ranked by: worth doing, affordable, gain per gold at risk.
    type Ranked = ((bool, bool), f64, u8, f64, RefineOdds);
    let mut best: Option<Ranked> = None;
    for to in item.refine + 1..=(item.refine + 3).min(10) {
        let odds = refine_odds(rules, quality, item.refine, to, item.refine_fails)?;
        let next = refined(rules, item, to);
        let gain = if worn {
            score(
                before,
                model.evaluate(
                    &model.swap(&model.base, Some(item), Some(&next)),
                    &Modifiers::default(),
                ),
                &plan.objective,
            )
        } else {
            let with = |i: &Item| {
                model.evaluate(
                    &model.swap(&model.base, None, Some(i)),
                    &Modifiers::default(),
                )
            };
            score(with(item), with(&next), &plan.objective)
        };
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
