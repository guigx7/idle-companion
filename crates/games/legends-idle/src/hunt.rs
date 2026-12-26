//! Hunt Advisor: compares zones per champion, keeping observed rates and estimates apart.

use crate::catalog::*;
use crate::formulas::*;
use crate::state::Player;
use idle_core::{ActivitySession, AdvisorContext};
use serde::Serialize;
use std::collections::BTreeMap;
use ts_rs::TS;

/// Sessions are comparable while the champion is about the same.
const LEVEL_WINDOW: u32 = 5;
const MIN_HOURS: f64 = 0.05;
/// Shorter samples are shown but never decide anything: travel and luck still dominate them.
pub const RELIABLE_HOURS: f64 = 0.25;
/// The game suggests another zone from +10 % XP.
pub const MIN_ZONE_GAIN: f64 = 1.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ZoneFit {
    Locked,
    Dangerous,
    Ideal,
    TooEasy,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ObservedRate {
    pub hours: f64,
    pub sessions: u32,
    pub xp_per_hour: f64,
    /// Unknown for hunts seen only out of focus.
    pub gold_per_hour: Option<f64>,
    pub kills_per_hour: Option<f64>,
    pub potions_per_hour: Option<f64>,
    #[ts(type = "number")]
    pub last_at: i64,
    /// Long enough to compare zones.
    pub reliable: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ZoneOption {
    pub zone_id: String,
    pub name: String,
    pub levels: (u32, u32),
    pub opens_at: u32,
    pub fit: ZoneFit,
    pub current: bool,
    pub xp_per_kill: Option<f64>,
    pub gold_per_kill: Option<f64>,
    pub observed: Option<ObservedRate>,
    /// Low and high XP/h. Only present when another zone was measured.
    pub estimated_xp: Option<(f64, f64)>,
    pub estimated_gold: Option<(f64, f64)>,
    /// Monster damage relative to the zone where the champion hunts now.
    pub relative_danger: Option<f64>,
    pub kills_per_item: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HuntPlan {
    pub champion_id: String,
    pub level: u32,
    pub zones: Vec<ZoneOption>,
    pub hours_to_level: Option<f64>,
}

fn position(zone: &Zone, level: u32) -> f64 {
    let (low, high) = zone.levels;
    if high <= low {
        return 0.0;
    }
    (f64::from(level.clamp(low, high) - low)) / f64::from(high - low)
}

/// Geometric interpolation: yields and health grow roughly exponentially with level.
fn between(ends: (f64, f64), t: f64) -> f64 {
    if ends.0 > 0.0 && ends.1 > 0.0 {
        ends.0 * (ends.1 / ends.0).powf(t)
    } else {
        ends.0 + (ends.1 - ends.0) * t
    }
}

fn average(zone: &Zone, level: u32, pick: impl Fn(&ZoneMonster) -> (f64, f64)) -> f64 {
    let t = position(zone, level);
    // Elites are rare spawns: they would distort the average.
    let common: Vec<f64> = zone
        .monsters
        .iter()
        .filter(|m| !m.boss && !m.elite)
        .map(|m| between(pick(m), t))
        .collect();
    if common.is_empty() {
        0.0
    } else {
        common.iter().sum::<f64>() / common.len() as f64
    }
}

fn toughness(zone: &Zone, level: u32) -> f64 {
    // Published health is in the screen units of the monster's own level.
    let monster = level.clamp(zone.levels.0, zone.levels.1);
    average(zone, level, |m| m.health) / screen_scale(monster) * level_gap(level, monster)
}

fn threat(zone: &Zone, level: u32) -> f64 {
    let monster = level.clamp(zone.levels.0, zone.levels.1);
    average(zone, level, |m| m.damage) / screen_scale(monster) * level_gap(level, monster)
}

pub fn observe<'a>(
    sessions: impl Iterator<Item = &'a ActivitySession>,
    level: u32,
) -> Option<ObservedRate> {
    // Metric → (total, hours in which it was measured).
    let mut totals: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    let (mut hours, mut count, mut last_at) = (0.0, 0, 0);
    for s in sessions {
        let at = s.context.get("level").and_then(|l| l.as_u64()).unwrap_or(0) as u32;
        if at.abs_diff(level) > LEVEL_WINDOW {
            continue;
        }
        hours += s.hours();
        count += 1;
        last_at = last_at.max(s.last_at);
        for (metric, value) in &s.metrics {
            let total = totals.entry(metric).or_default();
            total.0 += value;
            total.1 += s.hours();
        }
    }
    if hours < MIN_HOURS {
        return None;
    }
    let rate = |metric: &str| {
        totals
            .get(metric)
            .filter(|(_, h)| *h >= MIN_HOURS)
            .map(|(total, h)| total / h)
    };
    Some(ObservedRate {
        hours,
        sessions: count,
        xp_per_hour: rate("xp")?,
        gold_per_hour: rate("gold"),
        kills_per_hour: rate("kills"),
        potions_per_hour: rate("potions"),
        last_at,
        reliable: hours >= RELIABLE_HOURS,
    })
}

pub fn plan(
    context: &AdvisorContext,
    catalog: &Catalog,
    player: &Player,
    champion: &str,
) -> HuntPlan {
    let level = player.level(champion).max(1);
    let member = player.team.iter().find(|m| m.champion_id == champion);
    let current = member
        .filter(|m| m.hunting)
        .and_then(|m| m.zone_id.as_deref());
    let seen = |zone: &str| {
        observe(
            crate::pace::without_overlap(&context.sessions)
                .filter(|s| s.actor_id == champion && s.place_id == zone),
            level,
        )
    };
    // Reference: the best measured zone, used to extrapolate the others.
    let reference = catalog
        .zones
        .iter()
        .filter_map(|z| Some((z, seen(&z.id)?)))
        .max_by(|a, b| a.1.hours.total_cmp(&b.1.hours));
    let here = current.and_then(|id| catalog.zone(id));
    let yields = |z: &Zone| {
        let y = z.yields.get(champion)?;
        let t = position(z, level);
        let share = xp_share(level, z.levels.1);
        Some((between(y.xp, t) * share, between(y.gold, t)))
    };

    let zones = catalog
        .zones
        .iter()
        .map(|z| {
            let per_kill = yields(z);
            let fit = if level < z.opens_at {
                ZoneFit::Locked
            } else if level < z.levels.0 {
                ZoneFit::Dangerous
            } else if level <= z.levels.1 {
                ZoneFit::Ideal
            } else {
                ZoneFit::TooEasy
            };
            let observed = seen(&z.id);
            let estimate = reference
                .as_ref()
                .filter(|(r, _)| {
                    r.id != z.id
                        && !observed.as_ref().is_some_and(|o| o.reliable)
                        && fit != ZoneFit::Locked
                })
                .and_then(|(r, rate)| {
                    let (xp, gold) = per_kill?;
                    let (ref_xp, ref_gold) = yields(r)?;
                    if rate.xp_per_hour <= 0.0 || ref_xp <= 0.0 || ref_gold <= 0.0 {
                        return None;
                    }
                    // Two physical bounds: either travel dominates (same kill rate) or fighting does
                    // (kill rate falls with monster toughness).
                    let ratio = toughness(r, level) / toughness(z, level).max(1e-9);
                    let bounds = (ratio.min(1.0), ratio.max(1.0));
                    let scale = |total: f64, own: f64, reference: f64| {
                        let rate = total * own / reference;
                        (rate * bounds.0, rate * bounds.1)
                    };
                    Some((
                        scale(rate.xp_per_hour, xp, ref_xp),
                        rate.gold_per_hour.map(|g| scale(g, gold, ref_gold)),
                    ))
                });
            ZoneOption {
                zone_id: z.id.clone(),
                name: z.name.clone(),
                levels: z.levels,
                opens_at: z.opens_at,
                fit,
                current: current == Some(z.id.as_str()),
                xp_per_kill: per_kill.map(|p| p.0),
                gold_per_kill: per_kill.map(|p| p.1),
                observed,
                estimated_xp: estimate.map(|e| e.0),
                estimated_gold: estimate.and_then(|e| e.1),
                relative_danger: here
                    .map(|h| threat(z, level) / threat(h, level).max(1e-9))
                    .filter(|v| v.is_finite()),
                kills_per_item: z.kills_per_item,
            }
        })
        .collect();

    let hours_to_level = current.and_then(seen).zip(member).and_then(|(rate, m)| {
        (rate.xp_per_hour > 0.0).then(|| (m.xp_to_level - m.xp).max(0.0) / rate.xp_per_hour)
    });
    HuntPlan {
        champion_id: champion.to_owned(),
        level,
        zones,
        hours_to_level,
    }
}
