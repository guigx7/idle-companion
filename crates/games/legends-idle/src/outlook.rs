//! Will this item still be worn in a while? Gold and essence only go to the ones that will.
//! Product heuristic, see `docs/legends-idle/formula-coverage.md`.

use crate::catalog::{Catalog, CraftRules, QUALITIES};
use crate::formulas::{band_full_until, is_scaled};
use crate::state::{Item, Player};
use serde::Serialize;
use ts_rs::TS;

/// Levels at full strength an item must still have ahead.
const LEVELS_AHEAD: u32 = 25;
/// Letters below A are found all the time: they are always on their way out.
const LASTING_QUALITY: usize = 3;
/// From S on, the band can be raised at the Ornn, so age stops mattering.
const RAISABLE_QUALITY: usize = 4;
/// Last refine level without the risk of going backwards.
const SAFE_REFINE: u8 = 6;
/// An A may still be replaced by an S: stop refining where attempts start to fail often.
const EASY_CHANCE: f64 = 2.0 / 3.0;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Outlook {
    pub lasts: bool,
    pub reason: String,
    /// How far refining is worth it. Zero when it is not.
    pub refine_to: u8,
}

/// The verdict for an item on a champion, following the champion's build.
pub fn of(catalog: &Catalog, player: &Player, champion: &str, item: &Item) -> Option<Outlook> {
    let outlook = judge(catalog.rules.as_ref()?, item, player.level(champion));
    // There is a single slot for boots: another pair in the build means these will leave.
    let boots: Vec<_> = crate::inventory::path_items(catalog, player, champion)
        .into_iter()
        .filter_map(|id| catalog.items.get(id))
        .filter(|d| d.tier == "boots")
        .collect();
    match boots.first() {
        Some(wanted) if item.is_boots() && boots.iter().all(|b| b.id != item.item_id) => {
            Some(Outlook {
                lasts: false,
                reason: format!("A build pede {}.", wanted.name),
                refine_to: 0,
            })
        }
        _ => Some(outlook),
    }
}

fn judge(rules: &CraftRules, item: &Item, level: u32) -> Outlook {
    let quality = item.quality_index();
    let leaving = |reason: String| Outlook {
        lasts: false,
        reason,
        refine_to: 0,
    };
    match item.tier.as_str() {
        "basic" => return leaving("Item básico: um lendário toma o lugar dele.".into()),
        "epic" => return leaving("Item épico: um lendário toma o lugar dele.".into()),
        "legendary" | "boots" => {}
        _ => return leaving("Falta conhecer este item.".into()),
    }
    if quality < LASTING_QUALITY {
        return leaving(format!(
            "Letra {}: sai assim que cair um melhor.",
            QUALITIES[quality]
        ));
    }
    let ages = item.stats.keys().any(|k| is_scaled(k));
    if quality < RAISABLE_QUALITY && ages {
        let Some(band) = item.band() else {
            return leaving("Falta ler a faixa deste item.".into());
        };
        let until = band_full_until(band);
        if until < level + LEVELS_AHEAD {
            let when = if until <= level {
                "perde"
            } else {
                "vai perder"
            };
            return leaving(format!(
                "Faixa {band}: {when} força a partir do nível {until}."
            ));
        }
    }
    let refine_to = if quality >= RAISABLE_QUALITY {
        SAFE_REFINE
    } else {
        rules
            .refine_chance
            .iter()
            .take(usize::from(SAFE_REFINE))
            .take_while(|row| row.get(quality).is_some_and(|c| *c >= EASY_CHANCE))
            .count() as u8
    };
    Outlook {
        lasts: true,
        reason: format!("Letra {} e com força por muito tempo.", QUALITIES[quality]),
        refine_to,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Stats;
    use crate::formulas::tests::rules;

    fn item(tier: &str, quality: &str, band: u32, stat: &str) -> Item {
        Item {
            tier: tier.into(),
            quality: quality.into(),
            band_born: Some(band),
            stats: Stats::from([(stat.into(), 10.0)]),
            ..Default::default()
        }
    }

    #[test]
    fn only_items_that_stay_are_worth_refining() {
        let to = |i: Item, level| judge(&rules(), &i, level).refine_to;
        assert_eq!(to(item("legendary", "A", 50, "ad"), 72), 4);
        assert_eq!(to(item("legendary", "B", 50, "ad"), 72), 0);
        assert_eq!(to(item("epic", "S", 50, "ad"), 72), 0);
        // Already past, and about to be past, its full strength.
        assert_eq!(to(item("legendary", "A", 20, "ad"), 77), 0);
        assert_eq!(to(item("legendary", "A", 50, "ad"), 85), 0);
        // Attack speed does not age, and an S can have its band raised.
        assert_eq!(to(item("boots", "A", 1, "attackSpeed"), 77), 4);
        assert_eq!(to(item("legendary", "S", 20, "ad"), 77), 6);
    }
}
