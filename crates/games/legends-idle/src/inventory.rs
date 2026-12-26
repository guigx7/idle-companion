//! Inventory Analyzer: a destination and a reason for every instance. Conservative by design:
//! anything rare, invested in, protected or not understood is kept.

use crate::catalog::Catalog;
use crate::gear::GearPlan;
use crate::ornn::{CraftKind, CraftPlan, meltable};
use crate::state::{Item, Player};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Destination {
    Worn,
    Equip,
    Keep,
    Merge,
    Melt,
    Sell,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SortedItem {
    pub item: Item,
    pub destination: Destination,
    pub champion_id: Option<String>,
    pub reason: String,
}

/// Items other advisors count on: they must not be consumed.
pub fn reserved(catalog: &Catalog, player: &Player, gear: &[GearPlan]) -> BTreeSet<String> {
    let targets = target_items(catalog, player, gear);
    let mut out: BTreeSet<String> = gear
        .iter()
        .flat_map(|g| g.proposed.iter().map(|i| i.id.clone()))
        .collect();
    for item in &player.items {
        // Keep the best copy of each item a build wants.
        if targets.contains(item.item_id.as_str()) {
            let best = player
                .items
                .iter()
                .filter(|i| i.item_id == item.item_id)
                .max_by_key(|i| (i.quality_index(), i.refine, i.band(), i.id.clone()));
            out.extend(best.map(|i| i.id.clone()));
        }
    }
    out
}

fn target_items<'a>(catalog: &'a Catalog, player: &Player, gear: &[GearPlan]) -> BTreeSet<&'a str> {
    let mut out = BTreeSet::new();
    for plan in gear {
        let Some(tree) = catalog.trees.get(&plan.champion_id) else {
            continue;
        };
        let ranks = player
            .champions
            .get(&plan.champion_id)
            .and_then(|c| c.tree.as_ref())
            .map(|t| t.ranks.clone())
            .unwrap_or_default();
        let invested = |p: usize| crate::talents::path_points(tree, &ranks, p);
        let top = (0..tree.paths.len()).map(invested).max().unwrap_or(0);
        for (index, path) in tree.paths.iter().enumerate() {
            if invested(index) == top {
                out.extend(path.items.iter().map(String::as_str));
            }
        }
    }
    out
}

pub fn sort(
    catalog: &Catalog,
    player: &Player,
    gear: &[GearPlan],
    craft: &CraftPlan,
) -> Vec<SortedItem> {
    let equip: BTreeMap<&str, &GearPlan> = gear
        .iter()
        .flat_map(|g| g.swaps.iter().map(move |s| (s.add.id.as_str(), g)))
        .collect();
    let merging: BTreeSet<&str> = craft
        .options
        .iter()
        .filter(|o| o.kind == CraftKind::Merge && o.order.is_some())
        .flat_map(|o| o.items.iter().map(|i| i.id.as_str()))
        .collect();
    let missing_essence: BTreeSet<&str> = craft
        .options
        .iter()
        .filter_map(|o| o.essence.as_ref())
        .filter(|e| e.have.unwrap_or(0) < e.worst.unwrap_or(1))
        .map(|e| e.quality.as_str())
        .collect();
    let targets = target_items(catalog, player, gear);
    let reserved = reserved(catalog, player, gear);
    let top_level = gear.iter().map(|g| g.level).max().unwrap_or(0);

    player
        .items
        .iter()
        .map(|item| {
            let mut champion_id = item.worn_by.clone();
            let (destination, reason) = if let Some(plan) = equip.get(item.id.as_str()) {
                champion_id = Some(plan.champion_id.clone());
                (
                    Destination::Equip,
                    format!("Melhora {}.", catalog.champion_name(&plan.champion_id)),
                )
            } else if item.worn_by.is_some() {
                (Destination::Worn, "Em uso.".into())
            } else if item.tier == "junk" {
                (
                    Destination::Sell,
                    "Item de venda: não tem outro uso.".into(),
                )
            } else if !item.is_gear() {
                (Destination::Keep, "Consumível.".into())
            } else if item.locked {
                (Destination::Keep, "Trancado por você.".into())
            } else if item.tier == "legendary" || item.quality_index() >= 3 {
                (Destination::Keep, "Raro demais para descartar.".into())
            } else if item.refine > 0 || item.refine_fails > 0 || item.sockets > 0 {
                (Destination::Keep, "Já recebeu investimento.".into())
            } else if merging.contains(item.id.as_str()) {
                (
                    Destination::Merge,
                    "Três iguais viram um da letra seguinte, sem risco.".into(),
                )
            } else if reserved.contains(&item.id) && targets.contains(item.item_id.as_str()) {
                (
                    Destination::Keep,
                    "Faz parte de uma build que você segue.".into(),
                )
            } else if item.band().is_none() {
                (Destination::Keep, "Faixa desconhecida.".into())
            } else if item.band() > Some(top_level) {
                (
                    Destination::Keep,
                    format!("Serve a partir do nível {}.", item.band().unwrap_or(0)),
                )
            } else if gear.is_empty() || !catalog.items.contains_key(&item.item_id) {
                (
                    Destination::Keep,
                    "Faltam dados para avaliar com segurança.".into(),
                )
            } else if meltable(item)
                && missing_essence.contains(
                    crate::catalog::QUALITIES
                        [crate::formulas::essence_quality(item.quality_index())],
                )
            {
                (
                    Destination::Melt,
                    format!(
                        "Não melhora o time; rende {} essência(s) para refinar.",
                        crate::formulas::melt_yield(&item.tier, item.refine).unwrap_or(1)
                    ),
                )
            } else {
                (
                    Destination::Sell,
                    "Não melhora nenhum campeão do time.".into(),
                )
            };
            SortedItem {
                item: item.clone(),
                destination,
                champion_id,
                reason,
            }
        })
        .collect()
}
