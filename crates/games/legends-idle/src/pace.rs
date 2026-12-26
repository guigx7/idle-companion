//! XP pace of champions out of focus. The game only details the hunt of the focused champion, but
//! every team update carries everyone's XP: the difference over time is a measurement too.

use crate::state::TeamMember;
use idle_core::{ActivitySession, NormalizedSnapshot, Section};
use std::collections::BTreeMap;

const MAX_SAFE_GAP_MS: i64 = 5 * 60_000;

fn members(section: Option<&Section>) -> Vec<TeamMember> {
    section
        .and_then(|s| serde_json::from_value(s.data.clone()).ok())
        .unwrap_or_default()
}

fn is_derived(session: &ActivitySession) -> bool {
    session.context.get("derived").and_then(|v| v.as_bool()) == Some(true)
}

/// XP earned between two observations. `None` when it cannot be known.
fn gained(before: &TeamMember, after: &TeamMember) -> Option<f64> {
    let xp = match after.level.checked_sub(before.level)? {
        0 => after.xp - before.xp,
        1 => before.xp_to_level - before.xp + after.xp,
        _ => return None, // the size of the skipped level is unknown
    };
    (xp >= 0.0).then_some(xp)
}

/// Adds one session per champion hunting out of focus, extending the previous one while the zone
/// and level stay the same.
pub fn track(
    known: &BTreeMap<String, Section>,
    recent: &[ActivitySession],
    snapshot: &mut NormalizedSnapshot,
) {
    let (Some(old), Some(new)) = (known.get("team"), snapshot.sections.get("team")) else {
        return;
    };
    let (from, to) = (old.observed_at, new.observed_at);
    // A long silence may hide a death, a rest or another zone.
    if to <= from || to - from > MAX_SAFE_GAP_MS {
        return;
    }
    let before = members(Some(old));
    let source = snapshot.source;
    let mut found = vec![];
    for now in members(Some(new)) {
        let Some(was) = before.iter().find(|m| m.champion_id == now.champion_id) else {
            continue;
        };
        let (Some(zone), true) = (&now.zone_id, now.hunting && was.hunting && !now.focused) else {
            continue;
        };
        if was.zone_id.as_ref() != Some(zone) {
            continue;
        }
        let Some(xp) = gained(was, &now) else {
            continue;
        };
        let open = recent.iter().find(|s| {
            is_derived(s)
                && s.actor_id == now.champion_id
                && &s.place_id == zone
                && s.last_at == from
                && s.context.get("level").and_then(|l| l.as_u64()) == Some(now.level.into())
        });
        let earlier = open.and_then(|s| s.metrics.get("xp")).copied();
        found.push(ActivitySession {
            actor_id: now.champion_id.clone(),
            place_id: zone.clone(),
            started_at: open.map_or(from, |s| s.started_at),
            last_at: to,
            metrics: [("xp".to_owned(), earlier.unwrap_or(0.0) + xp)].into(),
            context: serde_json::json!({ "level": now.level, "derived": true }),
            source,
        });
    }
    snapshot.sessions.extend(found);
}

/// The game's own report covers the whole hunt, including the time out of focus. Derived sessions
/// inside it would count the same XP twice.
pub fn without_overlap(sessions: &[ActivitySession]) -> impl Iterator<Item = &ActivitySession> {
    sessions.iter().filter(move |s| {
        !is_derived(s)
            || !sessions.iter().any(|o| {
                !is_derived(o)
                    && o.actor_id == s.actor_id
                    && o.started_at <= s.started_at
                    && o.last_at >= s.last_at
            })
    })
}
