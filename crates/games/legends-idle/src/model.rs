//! Comparative combat model. It ranks alternatives for one champion; it does not simulate the game.
//!
//! Damage = basic attacks + abilities, using documented ratios, class factors, cooldowns and
//! resistances. When live telemetry exists, each source is calibrated to the share actually
//! observed. Movement, target count, special item effects and conditional talents are not modelled,
//! so results are always labelled as estimates.

use crate::catalog::*;
use crate::formulas::*;
use crate::state::{Item, Player, Telemetry, WornRef};
use std::collections::BTreeMap;

/// A sheet read a few levels ago, corrected by the published growth, still beats rebuilding the
/// attributes without talents.
const SHEET_LEVELS: u32 = 10;

/// Pressure against which damage and survival are compared.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    pub armor: f64,
    pub magic_resistance: f64,
}

impl Default for Target {
    fn default() -> Self {
        Self {
            armor: 30.0,
            magic_resistance: 30.0,
        }
    }
}

impl Target {
    pub fn of_zone(zone: Option<&Zone>) -> Self {
        let Some(zone) = zone else {
            return Self::default();
        };
        let common: Vec<&ZoneMonster> = zone.monsters.iter().filter(|m| !m.boss).collect();
        if common.is_empty() {
            return Self::default();
        }
        let n = common.len() as f64;
        Self {
            armor: common.iter().map(|m| m.armor).sum::<f64>() / n,
            magic_resistance: common.iter().map(|m| m.magic_resistance).sum::<f64>() / n,
        }
    }
}

/// Multipliers that talents apply on top of attributes.
#[derive(Debug, Clone, Default)]
pub struct Modifiers {
    /// `attack`, `q`, `w`, `e`, `r`, `item` → damage multiplier.
    pub damage: BTreeMap<String, f64>,
    /// Ability → cooldown multiplier.
    pub cooldown: BTreeMap<String, f64>,
    pub damage_taken: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub damage: f64,
    pub endurance: f64,
}

pub struct ChampionModel<'a> {
    champion: &'a Champion,
    factors: ClassFactors,
    pub level: u32,
    pub base: Stats,
    base_attack_speed: f64,
    base_ad: f64,
    calibration: BTreeMap<String, f64>,
    constant_damage: f64,
    /// Attack damage from excess critical chance already inside `base`.
    counted_overflow: f64,
    physical_taken: f64,
    pub target: Target,
    /// Attributes were rebuilt from the wiki because the game only shows the focused champion's.
    pub derived: bool,
    pub calibrated: bool,
}

fn get(stats: &Stats, key: &str) -> f64 {
    stats.get(key).copied().unwrap_or(0.0)
}

fn at_rank(values: &[f64], rank: u32) -> f64 {
    values
        .get(rank.saturating_sub(1) as usize)
        .or(values.last())
        .copied()
        .unwrap_or(0.0)
}

/// Linear between published levels — `/formulas/atributos-por-nivel`.
pub fn growth_at(champion: &Champion, stat: &str, level: u32) -> Option<f64> {
    let points = champion.growth.get(stat)?;
    let after = points.iter().position(|(l, _)| *l >= level);
    match after {
        Some(0) => Some(points[0].1),
        Some(i) => {
            let ((l0, v0), (l1, v1)) = (points[i - 1], points[i]);
            let t = f64::from(level - l0) / f64::from(l1 - l0);
            Some(v0 + (v1 - v0) * t)
        }
        None => points.last().map(|(_, v)| *v),
    }
}

/// The share of each attribute an item really contributes at the champion's level.
pub fn effective_stats(item: &Item, level: u32) -> Stats {
    let strength = item.band().map_or(1.0, |band| band_strength(band, level));
    item.stats
        .iter()
        .map(|(k, v)| {
            let scaled = if is_scaled(k) { v * strength } else { *v };
            (k.clone(), scaled)
        })
        .collect()
}

impl<'a> ChampionModel<'a> {
    pub fn build(
        catalog: &'a Catalog,
        player: &Player,
        champion_id: &str,
        target: Target,
    ) -> Option<Self> {
        let champion = catalog.champions.get(champion_id)?;
        let rules = catalog.rules.as_ref()?;
        let level = player.level(champion_id).max(1);
        let state = player.champions.get(champion_id);
        let growth = |stat| growth_at(champion, stat, level).unwrap_or(0.0);
        let base_attack_speed = growth_at(champion, "attackSpeed", 1).unwrap_or(0.65);
        let sheet = state
            .filter(|s| s.level.abs_diff(level) <= SHEET_LEVELS)
            .and_then(|s| Some((s, s.stats.clone()?)));
        let derived = sheet.is_none();
        let mut base = Stats::new();
        let mut read = Stats::new();
        if let Some((state, stats)) = sheet {
            base = stats;
            // The sheet calls it `maxHp`; items call it `hp`.
            let hp = get(&base, "maxHp");
            base.insert("hp".into(), hp);
            read = base.clone();
            for (sheet_key, stat) in [
                ("ad", "ad"),
                ("baseAd", "ad"),
                ("hp", "hp"),
                ("armor", "armor"),
                ("mr", "mr"),
                ("attackSpeed", "attackSpeed"),
            ] {
                let gained = growth(stat) - growth_at(champion, stat, state.level).unwrap_or(0.0);
                *base.entry(sheet_key.into()).or_default() += gained;
            }
            if let Some(was) = state
                .worn
                .as_ref()
                .filter(|_| player.knows_gear(champion_id))
            {
                let now: Vec<&Item> = player.worn(champion_id).collect();
                let same = |w: &WornRef, i: &Item| w.id == i.id && w.refine == i.refine;
                for old in was.iter().filter(|w| !now.iter().any(|i| same(w, i))) {
                    let item = effective_stats(&player.as_worn(old, catalog), level);
                    add_stats(&mut base, &item, base_attack_speed, -1.0);
                }
                for new in now.iter().filter(|i| !was.iter().any(|w| same(w, i))) {
                    let item = effective_stats(new, level);
                    add_stats(&mut base, &item, base_attack_speed, 1.0);
                }
            }
        } else {
            for stat in [
                "ad",
                "hp",
                "armor",
                "mr",
                "critDamage",
                "moveSpeed",
                "attackSpeed",
            ] {
                base.insert(stat.into(), growth(stat));
            }
            for item in player.worn(champion_id) {
                let item = effective_stats(item, level);
                add_stats(&mut base, &item, base_attack_speed, 1.0);
            }
        }
        let mut model = Self {
            champion,
            factors: rules
                .class_factors
                .get(champion_id)
                .cloned()
                .unwrap_or(ClassFactors {
                    ability: 1.0,
                    attack: 1.0,
                    item: 1.0,
                }),
            level,
            base_ad: if derived {
                growth("ad")
            } else {
                get(&base, "baseAd")
            },
            base,
            base_attack_speed,
            calibration: BTreeMap::new(),
            constant_damage: 0.0,
            counted_overflow: 0.0,
            physical_taken: 0.5,
            target,
            derived,
            calibrated: false,
        };
        if !derived {
            model.counted_overflow = model.overflow_damage(&read);
        }
        if let Some(telemetry) = player.telemetry.get(champion_id) {
            model.calibrate(telemetry);
        }
        Some(model)
    }

    /// Rescales every modelled source so the current mix matches the damage the player really dealt.
    fn calibrate(&mut self, telemetry: &Telemetry) {
        let mut observed: BTreeMap<&str, f64> = BTreeMap::new();
        for (key, amount) in &telemetry.dealt {
            let source = key.split('|').next().unwrap_or_default();
            *observed.entry(source).or_default() += amount.max(0.0);
        }
        let total: f64 = observed.values().sum();
        let taken_total: f64 = telemetry.taken.values().sum();
        if taken_total > 0.0 {
            let physical: f64 = telemetry
                .taken
                .iter()
                .filter(|(k, _)| k.ends_with("|physical"))
                .map(|(_, v)| v)
                .sum();
            self.physical_taken = physical / taken_total;
        }
        if total < 1_000.0 {
            return; // too small a sample to say anything about the mix
        }
        let modelled = self.sources(&self.base, &Modifiers::default());
        let mut explained = 0.0;
        for (source, value) in &modelled {
            let seen = observed.get(source.as_str()).copied().unwrap_or(0.0) / total;
            if *value > 0.0 {
                self.calibration.insert(source.clone(), seen / value);
                explained += seen;
            }
        }
        if explained <= 0.0 {
            self.calibration.clear();
            return;
        }
        // Passives, item effects and talent hits: real, but assumed not to change with attributes.
        self.constant_damage = (1.0 - explained).max(0.0);
        self.calibrated = true;
    }

    /// Yasuo and Yone share the critical chance and Q rules — `/campeoes/yasuo`, `/campeoes/yone`.
    fn is_windborn(&self) -> bool {
        matches!(self.champion.id.as_str(), "yasuo" | "yone")
    }

    fn crit_factor(&self) -> f64 {
        if self.is_windborn() { 2.0 } else { 1.0 }
    }

    /// Each 1 % of doubled critical chance above 100 % becomes 0.5 attack damage at level 1.
    fn overflow_damage(&self, stats: &Stats) -> f64 {
        if !self.is_windborn() {
            return 0.0;
        }
        let excess = (get(stats, "critChance") * self.crit_factor() - 1.0).max(0.0);
        excess * 100.0 * 0.5 * screen_scale(self.level)
    }

    /// Abilities shortened by attack speed instead of haste. The pages publish the shortest
    /// cooldown and the attack speed that reaches it; the path in between is assumed linear.
    fn attack_speed_cooldown(&self, slot: &str, attack_speed: f64) -> Option<f64> {
        let (full_at, shortest) = match (self.champion.id.as_str(), slot) {
            ("yasuo", "q") => (1.5, 1.33 / 4.0),
            ("yone", "q") => (1.38, 1.33 / 4.0),
            ("yone", "w") => (1.17, 6.0 / 14.0),
            _ => return None,
        };
        let start = self.base_attack_speed;
        let progress = ((attack_speed - start) / (full_at - start)).clamp(0.0, 1.0);
        Some(1.0 - progress * (1.0 - shortest))
    }

    fn sources(&self, stats: &Stats, mods: &Modifiers) -> BTreeMap<String, f64> {
        let ad = get(stats, "ad") + self.overflow_damage(stats) - self.counted_overflow;
        let ap = get(stats, "ap");
        let physical = damage_through(
            self.target.armor,
            get(stats, "armorPenPct"),
            get(stats, "lethality"),
        );
        let magic = damage_through(
            self.target.magic_resistance,
            get(stats, "magicPenPct"),
            get(stats, "magicPen"),
        );
        let crit = (get(stats, "critChance") * self.crit_factor()).clamp(0.0, 1.0);
        let crit_damage = get(stats, "critDamage").max(1.0);
        let boost = |source: &str| mods.damage.get(source).copied().unwrap_or(1.0);
        let mut out = BTreeMap::new();
        out.insert(
            "attack".to_owned(),
            ad * get(stats, "attackSpeed")
                * (1.0 + crit * (crit_damage - 1.0))
                * self.factors.attack
                * physical
                * boost("attack"),
        );
        let haste = 100.0 / (100.0 + get(stats, "abilityHaste").max(0.0));
        for (order, ability) in self
            .champion
            .abilities
            .iter()
            .filter(|a| a.slot != "p")
            .enumerate()
        {
            let rank = ability_rank(&ability.slot, order, self.level);
            let cooldown = at_rank(&ability.cooldown, rank);
            if rank == 0 || cooldown <= 0.0 {
                continue;
            }
            // Their Q crits like a basic attack, on the attack damage part only.
            let ability_crit = if self.is_windborn() && ability.slot == "q" {
                1.0 + crit * (crit_damage - 1.0)
            } else {
                1.0
            };
            let hit: f64 = ability
                .damage
                .iter()
                .map(|part| {
                    let raw = at_rank(&part.flat, rank)
                        + at_rank(&part.ad, rank) * ad * ability_crit
                        + at_rank(&part.bonus_ad, rank) * (ad - self.base_ad).max(0.0)
                        + at_rank(&part.ap, rank) * ap;
                    raw * match part.kind.as_str() {
                        "physical" => physical,
                        "magic" => magic,
                        _ => 1.0,
                    }
                })
                .sum();
            let shortened = self
                .attack_speed_cooldown(&ability.slot, get(stats, "attackSpeed"))
                .unwrap_or(haste);
            let cd =
                cooldown * shortened * mods.cooldown.get(&ability.slot).copied().unwrap_or(1.0);
            out.insert(
                ability.slot.clone(),
                hit * self.factors.ability / cd.max(0.25) * boost(&ability.slot),
            );
        }
        out
    }

    pub fn evaluate(&self, stats: &Stats, mods: &Modifiers) -> Metrics {
        let damage: f64 = self
            .sources(stats, mods)
            .iter()
            .map(|(source, value)| {
                if self.calibrated {
                    value * self.calibration.get(source).copied().unwrap_or(0.0)
                } else {
                    *value
                }
            })
            .sum::<f64>()
            + if self.calibrated {
                self.constant_damage * mods.damage.get("item").copied().unwrap_or(1.0)
            } else {
                0.0
            };
        let resist = self.physical_taken * get(stats, "armor")
            + (1.0 - self.physical_taken) * get(stats, "mr");
        let taken = if mods.damage_taken > 0.0 {
            mods.damage_taken
        } else {
            1.0
        };
        Metrics {
            damage,
            endurance: get(stats, "hp") * (1.0 + resist.max(0.0) / 100.0) / taken,
        }
    }

    pub fn baseline(&self) -> Metrics {
        self.evaluate(&self.base, &Modifiers::default())
    }

    /// Attributes after replacing `remove` with `add`.
    pub fn swap(&self, stats: &Stats, remove: Option<&Item>, add: Option<&Item>) -> Stats {
        let mut out = stats.clone();
        if let Some(item) = remove {
            add_stats(
                &mut out,
                &effective_stats(item, self.level),
                self.base_attack_speed,
                -1.0,
            );
        }
        if let Some(item) = add {
            add_stats(
                &mut out,
                &effective_stats(item, self.level),
                self.base_attack_speed,
                1.0,
            );
        }
        out
    }
}

/// Item attack speed is a percentage of the champion's base speed; everything else is additive.
fn add_stats(into: &mut Stats, from: &Stats, base_attack_speed: f64, sign: f64) {
    for (key, value) in from {
        let amount = if key == "attackSpeed" {
            value * base_attack_speed
        } else {
            *value
        };
        *into.entry(key.clone()).or_default() += sign * amount;
    }
}

/// How much each objective values damage; the rest goes to endurance. Product heuristic, not a
/// game rule.
pub fn damage_weight(objective: &str) -> f64 {
    match objective {
        "xp" | "gold" | "loot" => 0.75,
        "boss" => 0.7,
        "afk" => 0.3,
        _ => 0.55,
    }
}

/// Relative gain as a fraction: 0.05 means about 5 % better for the objective.
pub fn score(before: Metrics, after: Metrics, objective: &str) -> f64 {
    let ratio = |a: f64, b: f64| {
        if a > 0.0 && b > 0.0 {
            (b / a).ln()
        } else {
            0.0
        }
    };
    let w = damage_weight(objective);
    w * ratio(before.damage, after.damage) + (1.0 - w) * ratio(before.endurance, after.endurance)
}
