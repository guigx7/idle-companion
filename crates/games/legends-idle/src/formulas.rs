//! Pure, documented game formulas. Every function names its source page.
//! See `docs/legends-idle/formula-coverage.md`.

use crate::catalog::CraftRules;

/// Screen multiplier by level — `/formulas/atributos-por-nivel#escala`.
pub fn screen_scale(level: u32) -> f64 {
    let level = f64::from(level.max(1));
    if level <= 1000.0 {
        1621f64.powf(((level - 1.0) / 999.0).powf(1.08))
    } else {
        1621.0 * (1.0 + 1621f64.ln() * 1.08 * (level - 1000.0) / (999.0 * 1.5)).powf(1.5)
    }
}

/// Attributes whose on-screen value is multiplied by [`screen_scale`].
pub fn is_scaled(stat: &str) -> bool {
    matches!(stat, "ad" | "ap" | "hp" | "hpRegen" | "hpRegen5")
}

/// Attributes that grow with the square root of quality × refine — `/formulas/drops#letras`.
fn is_dampened(stat: &str) -> bool {
    matches!(
        stat,
        "attackSpeed"
            | "critChance"
            | "lifeSteal"
            | "moveSpeed"
            | "moveSpeedPct"
            | "tenacity"
            | "omnivamp"
            | "healShieldPower"
    )
}

/// Value of an item attribute from its quality-A reference.
pub fn item_stat(rules: &CraftRules, stat: &str, base: f64, quality: usize, refine: u8) -> f64 {
    let letter = rules.quality.get(quality).copied().unwrap_or(1.0);
    let gain = refine_gain(rules, refine);
    if matches!(stat, "armorPenPct" | "magicPenPct") {
        base * letter
    } else if is_dampened(stat) {
        base * (letter * (1.0 + gain)).sqrt()
    } else {
        base * letter * (1.0 + gain)
    }
}

pub fn refine_gain(rules: &CraftRules, refine: u8) -> f64 {
    match refine {
        0 => 0.0,
        n => rules
            .refine_gain
            .get(usize::from(n) - 1)
            .copied()
            .unwrap_or(0.0),
    }
}

/// Last level at which an item of this band is at full strength — `/sistemas/qualidade#faixas`.
pub fn band_full_until(band: u32) -> u32 {
    match band {
        0..20 => 20,
        20..50 => 50,
        _ => (band / 50 + 1) * 50,
    }
}

/// Relative strength of the level-scaled attributes of an old item.
pub fn band_strength(band: u32, level: u32) -> f64 {
    let past = level.saturating_sub(band_full_until(band));
    1.0 / (1.0 + 0.12 * f64::from(past) / 50.0)
}

/// Fraction of damage that gets through a resistance — `/formulas/dano#resistencia`.
pub fn damage_through(resistance: f64, pen_pct: f64, pen_flat: f64) -> f64 {
    if resistance <= 0.0 {
        // Inferred from the documented −30 → 123.1 % example: 2 − 100 / (100 − r).
        return (2.0 - 100.0 / (100.0 - resistance)) * (1.0 + 0.0015 * pen_flat);
    }
    let after_pct = resistance * (1.0 - pen_pct);
    let left = (after_pct - pen_flat).max(0.0);
    let excess = (pen_flat - after_pct).max(0.0);
    100.0 / (100.0 + left) * (1.0 + 0.0015 * excess)
}

/// Damage divisor/multiplier per level the monster is above the champion.
pub fn level_gap(champion: u32, monster: u32) -> f64 {
    1.05f64.powi(monster.saturating_sub(champion) as i32)
}

/// Share of XP kept above the zone range — 2 % less per level, down to 10 %.
pub fn xp_share(level: u32, zone_top: u32) -> f64 {
    (1.0 - 0.02 * f64::from(level.saturating_sub(zone_top))).max(0.1)
}

/// Talent points owned at a level — `/sistemas/arvores#pontos`.
pub fn talent_points(level: u32) -> u32 {
    let level = level.clamp(1, 500);
    2 + (level - 1) - u32::from(level >= 6)
}

pub fn level_for_points(points: u32) -> u32 {
    (1..=500)
        .find(|l| talent_points(*l) >= points)
        .unwrap_or(500)
}

/// Ability rank by unlock order — `/sistemas/arvores#ranks`.
pub fn ability_rank(slot: &str, unlock_order: usize, level: u32) -> u32 {
    let thresholds: &[u32] = match (slot, unlock_order) {
        ("r", _) => &[6, 155, 390],
        (_, 0) => &[1, 20, 50, 145, 315],
        (_, 1) => &[2, 25, 80, 230, 325],
        _ => &[3, 45, 85, 240, 400],
    };
    thresholds.iter().filter(|t| level >= **t).count() as u32
}

/// Expected and worst-case spending to raise an item's refine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RefineOdds {
    pub first_chance: f64,
    pub expected_attempts: f64,
    pub expected_gold: f64,
    /// Bounded only below +7, where a pity counter guarantees success and failures cost no level.
    pub worst_attempts: Option<u32>,
    pub worst_gold: Option<f64>,
}

/// `/sistemas/craft#refinar`. `fails` is the current streak on the first step.
pub fn refine_odds(
    rules: &CraftRules,
    quality: usize,
    from: u8,
    to: u8,
    fails: u32,
) -> Option<RefineOdds> {
    if from >= to || to > 10 {
        return None;
    }
    let gold_unit = *rules.refine_gold.get(quality)?;
    let chance = |target: u8| {
        rules
            .refine_chance
            .get(usize::from(target) - 1)
            .and_then(|r| r.get(quality))
            .copied()
    };
    // `climb[t]`: expected (attempts, gold) to go from t-1 to t starting without failures.
    let mut climb = [(0.0f64, 0.0f64); 11];
    let mut worst = Some((0u32, 0.0f64));
    let mut total = (0.0, 0.0);
    for target in 1..=to {
        let p = chance(target)?;
        let price = gold_unit * f64::from(target);
        let pity_step = |streak: u32| -> Option<(f64, u32)> {
            let guaranteed = rules
                .refine_pity
                .get(usize::from(target) - 1)?
                .get(quality)
                .copied()?;
            let risky = guaranteed.saturating_sub(streak);
            let attempts = (0..=risky).map(|k| (1.0 - p).powi(k as i32)).sum();
            Some((attempts, risky + 1))
        };
        if target <= 7 {
            let (attempts, _) = pity_step(0)?;
            climb[usize::from(target)] = (attempts, attempts * price);
        } else {
            // A failure at +7 or more loses one level, which must be climbed again.
            let previous = climb[usize::from(target) - 1];
            climb[usize::from(target)] = (
                (1.0 + (1.0 - p) * previous.0) / p,
                (price + (1.0 - p) * previous.1) / p,
            );
        }
        if target > from {
            let mut step = climb[usize::from(target)];
            if target <= 7 {
                let streak = if target == from + 1 { fails } else { 0 };
                let (attempts, max) = pity_step(streak)?;
                step = (attempts, attempts * price);
                worst = worst.map(|(a, g)| (a + max, g + f64::from(max) * price));
            } else {
                worst = None;
            }
            total.0 += step.0;
            total.1 += step.1;
        }
    }
    let first_target = from + 1;
    let certain =
        first_target <= 7 && fails >= rules.refine_pity[usize::from(first_target) - 1][quality];
    Some(RefineOdds {
        first_chance: if certain { 1.0 } else { chance(first_target)? },
        expected_attempts: total.0,
        expected_gold: total.1,
        worst_attempts: worst.map(|w| w.0),
        worst_gold: worst.map(|w| w.1),
    })
}

/// Essence returned by melting — `/sistemas/craft#derreter`.
pub fn melt_yield(tier: &str, refine: u8) -> Option<u32> {
    let base = match tier {
        "basic" | "boots" => 1,
        "epic" => 2,
        "legendary" => 5,
        _ => return None,
    };
    Some(base + u32::from(refine))
}

/// Quality of the essence involved when refining or melting an item.
pub fn essence_quality(quality: usize) -> usize {
    quality.clamp(1, 5)
}

/// Gold to raise an item to a band. Only documented bands are answered.
pub fn raise_gold(rules: &CraftRules, quality: usize, band: u32) -> Option<f64> {
    rules
        .raise_gold
        .iter()
        .find(|(b, _)| *b == band)?
        .1
        .get(quality.checked_sub(4)?)
        .copied()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Values published at `/sistemas/craft` and `/sistemas/qualidade` on 2026-12-26.
    pub(crate) fn rules() -> CraftRules {
        let pct = |rows: &[[f64; 7]]| {
            rows.iter()
                .map(|r| r.iter().map(|v| v / 100.0).collect())
                .collect()
        };
        CraftRules {
            quality: vec![0.73, 0.82, 0.91, 1.0, 1.10, 1.21, 1.34],
            refine_chance: pct(&[
                [97., 95., 92., 90., 88., 84., 78.],
                [93., 90., 87., 84., 80., 75., 67.],
                [88., 85., 81., 77., 72., 66., 56.],
                [83., 80., 75., 70., 65., 57., 46.],
                [74., 70., 65., 60., 55., 45., 40.],
                [54., 50., 45., 40., 35., 28., 24.],
                [50., 47., 43., 39., 34., 27., 23.],
                [44., 41., 37., 33., 29., 24., 21.],
                [38., 35., 31., 27., 24., 21., 18.],
                [32., 29., 25., 21., 18., 15., 12.],
            ]),
            refine_gold: vec![1250., 2500., 5000., 10000., 20000., 40000., 80000.],
            refine_pity: vec![
                vec![2, 2, 2, 2, 2, 2, 2],
                vec![2, 2, 2, 2, 2, 2, 3],
                vec![2, 2, 2, 2, 3, 3, 3],
                vec![2, 2, 2, 3, 3, 3, 4],
                vec![3, 3, 3, 3, 3, 4, 4],
                vec![3, 3, 4, 4, 5, 6, 7],
                vec![3, 4, 4, 4, 5, 6, 7],
            ],
            refine_gain: vec![0.02, 0.04, 0.07, 0.10, 0.14, 0.18, 0.23, 0.29, 0.36, 0.45],
            merge_chance: vec![1.0, 1.0, 0.25, 0.08, 0.03, 0.005],
            raise_gold: vec![(20, vec![34792., 69583., 139167.])],
            class_factors: Default::default(),
        }
    }

    fn close(a: f64, b: f64, tolerance: f64) {
        assert!((a - b).abs() <= tolerance, "{a} != {b}");
    }

    #[test]
    fn screen_scale_matches_published_table() {
        for (level, expected) in [
            (1, 1.0),
            (10, 1.05),
            (20, 1.1078),
            (50, 1.3295),
            (100, 1.84),
            (200, 3.65),
            (300, 7.45),
            (500, 32.86),
        ] {
            close(screen_scale(level), expected, 0.006);
        }
    }

    #[test]
    fn item_attributes_match_published_and_live_values() {
        let r = rules();
        // Wiki: Trinity Force SS +7 → ×1.4883 AD, ×1.22 attack speed.
        close(item_stat(&r, "ad", 1.0, 5, 7), 1.4883, 1e-9);
        close(item_stat(&r, "attackSpeed", 1.0, 5, 7), 1.22, 1e-3);
        // Live account, 2026-12-26: dagger C and long sword C.
        close(
            item_stat(&r, "attackSpeed", 0.10, 1, 0),
            0.09055385138137417,
            1e-12,
        );
        close(item_stat(&r, "ad", 10.0, 1, 0), 8.2, 1e-12);
    }

    #[test]
    fn old_items_lose_strength_as_published() {
        for (band, level, expected) in [
            (1, 20, 1.0),
            (1, 50, 0.933),
            (1, 100, 0.839),
            (20, 100, 0.893),
            (50, 150, 0.893),
            (100, 250, 0.806),
        ] {
            close(band_strength(band, level), expected, 0.001);
        }
    }

    #[test]
    fn resistance_matches_published_table() {
        for (resistance, expected) in [
            (-30.0, 1.231),
            (0.0, 1.0),
            (20.0, 0.833),
            (42.0, 0.704),
            (100.0, 0.5),
            (170.0, 0.37),
        ] {
            close(damage_through(resistance, 0.0, 0.0), expected, 0.001);
        }
        close(damage_through(20.0, 0.0, 30.0), 1.015, 1e-9);
        close(level_gap(10, 20), 1.629, 0.001);
        assert_eq!(level_gap(20, 10), 1.0);
    }

    #[test]
    fn talent_points_follow_the_published_rule() {
        assert_eq!(talent_points(1), 2);
        assert_eq!(talent_points(5), 6);
        assert_eq!(talent_points(6), 6);
        assert_eq!(talent_points(17), 17); // live account
        assert_eq!(talent_points(500), 500);
        assert_eq!(level_for_points(17), 17);
    }

    #[test]
    fn refine_costs_account_for_pity_and_regression() {
        let r = rules();
        // D, +0 → +1: 97 %, certain after two failures.
        let easy = refine_odds(&r, 0, 0, 1, 0).unwrap();
        close(easy.expected_attempts, 1.0 + 0.03 + 0.0009, 1e-9);
        assert_eq!(easy.worst_attempts, Some(3));
        assert_eq!(easy.worst_gold, Some(3750.0));
        // Two failures already: the next one is certain.
        let certain = refine_odds(&r, 0, 0, 1, 2).unwrap();
        assert_eq!(
            (certain.first_chance, certain.worst_attempts),
            (1.0, Some(1))
        );
        // +7 → +8 may regress, so it costs more than 1/p attempts and has no upper bound.
        let hard = refine_odds(&r, 3, 7, 8, 0).unwrap();
        assert!(hard.expected_attempts > 1.0 / 0.33);
        assert_eq!(hard.worst_gold, None);
        assert_eq!(refine_odds(&r, 3, 10, 11, 0), None);
    }

    #[test]
    fn refine_expectation_agrees_with_a_simulation() {
        let r = rules();
        let expected = refine_odds(&r, 1, 5, 9, 0).unwrap().expected_attempts;
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut random = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let runs = 60_000;
        let mut attempts = 0u64;
        for _ in 0..runs {
            let (mut level, mut fails) = (5usize, 0u32);
            while level < 9 {
                attempts += 1;
                let certain = level < 7 && fails >= r.refine_pity[level][1];
                if certain || random() < r.refine_chance[level][1] {
                    level += 1;
                    fails = 0;
                } else if level >= 7 {
                    level -= 1;
                    fails = 0;
                } else {
                    fails += 1;
                }
            }
        }
        let simulated = attempts as f64 / f64::from(runs);
        close(simulated / expected, 1.0, 0.02);
    }

    #[test]
    fn xp_falls_above_the_zone() {
        close(xp_share(105, 95), 0.8, 1e-9); // wiki example
        close(xp_share(400, 95), 0.1, 1e-9);
    }
}
