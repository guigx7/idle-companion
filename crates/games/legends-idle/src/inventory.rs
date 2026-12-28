//! Inventory Analyzer: a destination and a reason for every instance. An item is only kept for a
//! concrete reason; what is left is merged, melted or sold, whichever helps the team most.

use crate::catalog::{Catalog, QUALITIES};
use crate::formulas::{essence_quality, melt_yield};
use crate::gear::{Fit, GearPlan, best_upgrade};
use crate::ornn::{CraftKind, CraftOption, CraftPlan, meltable};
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
    /// Letter and amount obtained by melting it.
    pub essence: Option<(String, u32)>,
}

/// Letters below this one never refine anything worth keeping, so their essence is not saved.
const MELTED_FROM: usize = 3;

/// Items a proposed set counts on: they must not be consumed. A merge never leaves the player
/// without a copy (a failure keeps two), so wanted copies may take part in one.
pub fn reserved(gear: &[GearPlan]) -> BTreeSet<String> {
    gear.iter()
        .flat_map(|g| g.proposed.iter().chain(&g.current).map(|i| i.id.clone()))
        .collect()
}

/// The best copy among those nobody wears.
fn best_copy(player: &Player, item: &Item) -> bool {
    player
        .items
        .iter()
        .filter(|i| i.item_id == item.item_id && i.worn_by.is_none())
        .max_by_key(|i| (i.quality_index(), i.refine, i.band(), i.id.clone()))
        .is_some_and(|best| best.id == item.id)
}

/// A concrete reason to hold on to an item nobody wears, or `None` when it is spare.
fn worth_keeping(
    catalog: &Catalog,
    player: &Player,
    gear: &[GearPlan],
    targets: &BTreeSet<&str>,
    item: &Item,
) -> Option<String> {
    if item.locked {
        return Some("Trancado por você.".into());
    }
    let (Some(band), Some(definition)) = (item.band(), catalog.items.get(&item.item_id)) else {
        return Some("Faltam dados para avaliar com segurança.".into());
    };
    if gear.is_empty() {
        return Some("Falta ler o time para avaliar com segurança.".into());
    }
    if let Some((id, _)) = best_upgrade(catalog, player, gear, item, Fit::Later) {
        let name = catalog.champion_name(&id);
        return Some(format!("Melhora {name} a partir do nível {band}."));
    }
    let raises = player.items.iter().any(|other| {
        other.item_id == item.item_id
            && other.id != item.id
            && other.quality_index() >= 4
            && other.band() < Some(band)
    });
    if raises {
        return Some("Serve para subir de faixa a sua cópia melhor.".into());
    }
    // One spare copy at most, and only while someone could still wear it.
    let without = |g: &&GearPlan| g.proposed.iter().all(|i| i.item_id != item.item_id);
    if !best_copy(player, item) || !gear.iter().any(|g| without(&g)) {
        return None;
    }
    if targets.contains(item.item_id.as_str()) {
        return Some("Faz parte de uma build que você segue.".into());
    }
    if item.tier != "legendary" {
        return None;
    }
    if item.quality_index() > MELTED_FROM {
        return Some(format!(
            "Letra {} é rara: veja quanto vale no Mercado antes de se desfazer.",
            item.quality
        ));
    }
    if definition.special.is_empty() {
        return None;
    }
    // The effect of a legendary is real but not computed. It is worth a look when the attributes
    // already win or when the family is the champion's own.
    let compare = "Compare o Poder na mochila do jogo; sem seta verde, pode desfazer.";
    if let Some((id, _)) = best_upgrade(catalog, player, gear, item, Fit::Attributes) {
        let name = catalog.champion_name(&id);
        return Some(format!(
            "Tem atributos melhores para {name}, mas a troca perde um efeito que não entra na conta. {compare}"
        ));
    }
    let family = definition.family.as_ref()?;
    let fan = gear.iter().filter(without).find(|g| {
        catalog
            .champions
            .get(&g.champion_id)
            .is_some_and(|c| c.families.contains(family))
    })?;
    let name = catalog.champion_name(&fan.champion_id);
    Some(format!(
        "Combina com {name}, mas o efeito não entra na conta. {compare}"
    ))
}

/// Set the wiki lists for the talent path the champion follows. Every path when tied.
pub fn path_items<'a>(catalog: &'a Catalog, player: &Player, champion: &str) -> Vec<&'a str> {
    let Some(tree) = catalog.trees.get(champion) else {
        return vec![];
    };
    let ranks = player
        .champions
        .get(champion)
        .and_then(|c| c.tree.as_ref())
        .map(|t| t.ranks.clone())
        .unwrap_or_default();
    let invested = |p: usize| crate::talents::path_points(tree, &ranks, p);
    let top = (0..tree.paths.len()).map(invested).max().unwrap_or(0);
    let followed = tree.paths.iter().enumerate();
    followed
        .filter(|(index, _)| invested(*index) == top)
        .flat_map(|(_, path)| path.items.iter().map(String::as_str))
        .collect()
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
    let merging: BTreeMap<&str, &CraftOption> = craft
        .options
        .iter()
        .filter(|o| o.kind == CraftKind::Merge && o.order.is_some())
        .flat_map(|o| o.items.iter().map(move |i| (i.id.as_str(), o)))
        .collect();
    let refused: BTreeMap<&str, &str> = craft
        .options
        .iter()
        .filter(|o| o.kind == CraftKind::Merge && o.order.is_none())
        .flat_map(|o| {
            let why = o.blockers.first().map_or("", String::as_str);
            o.items.iter().map(move |i| (i.id.as_str(), why))
        })
        .collect();
    let targets: BTreeSet<&str> = gear
        .iter()
        .flat_map(|g| path_items(catalog, player, &g.champion_id))
        .collect();
    let melted = |item: &Item| {
        let letter = QUALITIES[essence_quality(item.quality_index())];
        Some((letter.to_owned(), melt_yield(&item.tier, item.refine)?))
    };

    let mut out: Vec<SortedItem> = vec![];
    let mut spare: Vec<&Item> = vec![];
    for item in &player.items {
        let mut champion_id = item.worn_by.clone();
        let (destination, reason) = if let Some(plan) = equip.get(item.id.as_str()) {
            champion_id = Some(plan.champion_id.clone());
            let name = catalog.champion_name(&plan.champion_id);
            (Destination::Equip, format!("Melhora {name}."))
        } else if item.worn_by.is_some() {
            (Destination::Worn, "Em uso.".into())
        } else if item.tier == "junk" {
            (
                Destination::Sell,
                "Item de venda: não tem outro uso.".into(),
            )
        } else if !item.is_gear() {
            (Destination::Keep, "Consumível.".into())
        } else if let Some(option) = merging.get(item.id.as_str()) {
            champion_id = option.champion_id.clone();
            (Destination::Merge, merge_reason(catalog, option))
        } else if let Some(why) = worth_keeping(catalog, player, gear, &targets, item) {
            (Destination::Keep, why)
        } else if craft.essence.is_none() && meltable(item) {
            (
                Destination::Keep,
                "Sobra, mas falta ler suas essências para escolher entre derreter e vender. Abra a mochila no jogo.".into(),
            )
        } else {
            spare.push(item);
            continue;
        };
        out.push(SortedItem {
            item: item.clone(),
            destination,
            champion_id,
            reason,
            essence: None,
        });
    }

    // Better letters come first, so the list starts with what matters.
    spare.sort_by(|a, b| (b.quality_index().cmp(&a.quality_index())).then_with(|| a.id.cmp(&b.id)));
    // One essence pays for one attempt: it is worth at least the gold of the attempt.
    let attempt = |letter: usize| {
        let rules = catalog.rules.as_ref();
        rules.and_then(|r| r.refine_gold.get(letter).copied())
    };
    for item in spare {
        let essence = melted(item).filter(|_| meltable(item));
        let quality = item.quality_index();
        let melting = quality >= MELTED_FROM
            && essence.as_ref().is_some_and(|(_, amount)| {
                let sale = item.sell_value.unwrap_or(0.0) / f64::from(*amount);
                attempt(quality).is_none_or(|gold| sale <= gold)
            });
        let (destination, mut reason) = match &essence {
            Some((letter, _)) if melting => (
                Destination::Melt,
                format!("Ninguém do time usa. A essência {letter} vale mais que o ouro da venda."),
            ),
            Some(_) if quality < MELTED_FROM => (
                Destination::Sell,
                format!(
                    "Ninguém do time usa, e letra {} não vale refino.",
                    item.quality
                ),
            ),
            Some(_) => (
                Destination::Sell,
                "Ninguém do time usa, e a venda rende mais que a essência.".into(),
            ),
            None => (
                Destination::Sell,
                "Ninguém do time usa, e o Ornn não derrete este item.".into(),
            ),
        };
        if let Some(why) = refused.get(item.id.as_str()).filter(|w| !w.is_empty()) {
            reason = format!("{reason} Trio não compensa: {}", lower_first(why));
        }
        if item.tier == "legendary" {
            reason.push_str(" Guarde só se for montar outro campeão.");
        }
        if item.sockets > 0 {
            reason.push_str(" Tem gema encaixada.");
        }
        out.push(SortedItem {
            item: item.clone(),
            destination,
            champion_id: None,
            reason,
            essence: essence.filter(|_| destination == Destination::Melt),
        });
    }
    out
}

fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

fn merge_reason(catalog: &Catalog, option: &CraftOption) -> String {
    let who = option
        .champion_id
        .as_deref()
        .map_or("o time", |id| catalog.champion_name(id));
    if option.chance >= 1.0 {
        return format!(
            "Três viram um {} sem risco, e ele melhora {who}.",
            option.to
        );
    }
    format!(
        "Vale arriscar: {:.0}% por tentativa, {:.0}% usando as {} cópias. Um {} melhora {who}.",
        option.chance * 100.0,
        option.overall_chance * 100.0,
        option.items.len(),
        option.to
    )
}
