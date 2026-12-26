//! Turns untrusted connector messages and import files into stored state.

use idle_core::*;
use idle_storage::{Ingest, Storage, StorageError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Larger than any real account export, small enough to bound memory.
pub const MAX_PAYLOAD_BYTES: usize = 4 * 1024 * 1024;
/// Enough to find the open session of every active champion.
const RECENT_SESSIONS: u32 = 32;
const MAX_SECTIONS: usize = 64;
const MAX_CLOCK_SKEW_MS: Millis = 10 * 60 * 1000;

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("payload too large ({0} bytes)")]
    TooLarge(usize),
    #[error("malformed payload: {0}")]
    Malformed(String),
    #[error("unknown game: {0}")]
    UnknownGame(String),
    #[error("source not allowed on this channel")]
    SourceNotAllowed,
    /// Demo data must never leave the demo profile and come back looking real.
    #[error("demo profiles cannot be exported or imported")]
    Demo,
    #[error(transparent)]
    Game(#[from] GameError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

pub fn parse(bytes: &[u8]) -> Result<RawSnapshot, SyncError> {
    if bytes.len() > MAX_PAYLOAD_BYTES {
        return Err(SyncError::TooLarge(bytes.len()));
    }
    serde_json::from_slice(bytes).map_err(|e| SyncError::Malformed(e.to_string()))
}

/// `allowed` prevents one channel from impersonating another (an imported file cannot claim to be
/// live telemetry).
pub fn ingest(
    registry: &GameRegistry,
    storage: &mut Storage,
    raw: &RawSnapshot,
    allowed: &[DataSource],
) -> Result<Ingest, SyncError> {
    let mut snapshot = check(registry, raw, allowed)?;
    let profile = stable_id(&[&raw.game_id, &raw.account_key]);
    if raw.source == DataSource::Live
        && let Some(plugin) = registry.get(&raw.game_id)
    {
        let known = storage.sections(&profile)?;
        let recent = storage.sessions(&profile, RECENT_SESSIONS)?;
        plugin.track(&known, &recent, &mut snapshot);
    }
    Ok(storage.apply_snapshot(&snapshot)?)
}

fn check(
    registry: &GameRegistry,
    raw: &RawSnapshot,
    allowed: &[DataSource],
) -> Result<NormalizedSnapshot, SyncError> {
    if !allowed.contains(&raw.source) {
        return Err(SyncError::SourceNotAllowed);
    }
    let sane = |text: &str, max: usize| !text.is_empty() && text.len() <= max;
    if !sane(&raw.account_key, 128) || !sane(&raw.event_id, 128) {
        return Err(SyncError::Malformed("invalid account or event id".into()));
    }
    if raw.display_name.as_ref().is_some_and(|n| n.len() > 128) {
        return Err(SyncError::Malformed("display name too long".into()));
    }
    if raw.sections.is_empty() || raw.sections.len() > MAX_SECTIONS {
        return Err(SyncError::Malformed("invalid number of sections".into()));
    }
    // A future timestamp would block every later update of the section.
    if raw.captured_at <= 0 || raw.captured_at > now_ms() + MAX_CLOCK_SKEW_MS {
        return Err(SyncError::Malformed("implausible timestamp".into()));
    }
    let plugin = registry
        .get(&raw.game_id)
        .ok_or_else(|| SyncError::UnknownGame(raw.game_id.clone()))?;
    Ok(plugin.validate_snapshot(raw)?)
}

const EXPORT_FORMAT: &str = "idle-companion-export";
const EXPORT_VERSION: u32 = 1;

/// Portable copy of a profile. Sections keep their own observation times.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Export {
    format: String,
    version: u32,
    game_id: String,
    schema_version: u32,
    account_key: String,
    display_name: String,
    sections: BTreeMap<String, Section>,
    sessions: Vec<ActivitySession>,
}

pub fn export(
    registry: &GameRegistry,
    storage: &Storage,
    profile_id: &str,
) -> Result<String, SyncError> {
    let profile = storage.profile(profile_id)?;
    if profile.is_demo {
        return Err(SyncError::Demo);
    }
    let plugin = registry
        .get(&profile.game_id)
        .ok_or_else(|| SyncError::UnknownGame(profile.game_id.clone()))?;
    let export = Export {
        format: EXPORT_FORMAT.into(),
        version: EXPORT_VERSION,
        schema_version: plugin.descriptor().snapshot_schema,
        account_key: storage.account_key(profile_id)?,
        display_name: profile.display_name,
        sections: storage.sections(profile_id)?,
        sessions: storage.sessions(profile_id, u32::MAX)?,
        game_id: profile.game_id,
    };
    serde_json::to_string_pretty(&export).map_err(|e| SyncError::Malformed(e.to_string()))
}

fn valid_session(session: &ActivitySession) -> bool {
    let short = |s: &str| !s.is_empty() && s.len() <= 64;
    short(&session.actor_id)
        && short(&session.place_id)
        && session.started_at > 0
        && session.last_at >= session.started_at
        && session.last_at <= now_ms() + MAX_CLOCK_SKEW_MS
        && session.metrics.len() <= 32
        && session.metrics.values().all(|v| v.is_finite() && *v >= 0.0)
}

/// Accepts an app export or a single snapshot in the bridge format. Everything goes through the
/// same validation as live data and is stored as imported. The whole file is checked before the
/// first write.
pub fn import(
    registry: &GameRegistry,
    storage: &mut Storage,
    text: &str,
) -> Result<String, SyncError> {
    if text.len() > MAX_PAYLOAD_BYTES * 4 {
        return Err(SyncError::TooLarge(text.len()));
    }
    let malformed = |e: serde_json::Error| SyncError::Malformed(e.to_string());
    let value: serde_json::Value = serde_json::from_str(text).map_err(malformed)?;
    let mut sessions = vec![];
    let mut snapshots = vec![];
    if value.get("format").is_some() {
        let file: Export = serde_json::from_value(value).map_err(malformed)?;
        if file.format != EXPORT_FORMAT || file.version != EXPORT_VERSION {
            return Err(SyncError::Malformed("unsupported export version".into()));
        }
        if !file.sessions.iter().all(valid_session) {
            return Err(SyncError::Malformed("invalid session".into()));
        }
        sessions = file.sessions;
        let mut by_time: BTreeMap<Millis, BTreeMap<String, serde_json::Value>> = BTreeMap::new();
        for (name, section) in file.sections {
            by_time
                .entry(section.observed_at)
                .or_default()
                .insert(name, section.data);
        }
        for (captured_at, sections) in by_time {
            snapshots.push(RawSnapshot {
                game_id: file.game_id.clone(),
                schema_version: file.schema_version,
                account_key: file.account_key.clone(),
                display_name: Some(file.display_name.clone()),
                event_id: String::new(),
                captured_at,
                source: DataSource::Import,
                sections,
            });
        }
    } else {
        let mut raw: RawSnapshot = serde_json::from_value(value).map_err(malformed)?;
        raw.source = DataSource::Import;
        snapshots.push(raw);
    }
    if snapshots.is_empty() {
        return Err(SyncError::Malformed("nothing to import".into()));
    }
    let mut ready = vec![];
    for mut raw in snapshots {
        // Same content, same id: importing a file twice changes nothing.
        let body = serde_json::to_string(&raw.sections).map_err(malformed)?;
        raw.event_id = stable_id(&["import", &raw.captured_at.to_string(), &body]);
        let target = stable_id(&[&raw.game_id, &raw.account_key]);
        if storage.profile(&target).is_ok_and(|p| p.is_demo) {
            return Err(SyncError::Demo);
        }
        ready.push(check(registry, &raw, &[DataSource::Import])?);
    }
    if let Some(last) = ready.last_mut() {
        last.sessions.extend(sessions.into_iter().map(|mut s| {
            s.source = DataSource::Import;
            s
        }));
    }
    let mut profile = String::new();
    for snapshot in &ready {
        profile = match storage.apply_snapshot(snapshot)? {
            Ingest::Applied { profile_id } | Ingest::Duplicate { profile_id } => profile_id,
        };
    }
    Ok(profile)
}
