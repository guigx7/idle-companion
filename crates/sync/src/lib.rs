//! Turns untrusted connector messages and import files into stored state.

use idle_core::*;
use idle_storage::{Ingest, Storage, StorageError};

/// Larger than any real account export, small enough to bound memory.
pub const MAX_PAYLOAD_BYTES: usize = 4 * 1024 * 1024;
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
    let normalized = plugin.validate_snapshot(raw)?;
    Ok(storage.apply_snapshot(&normalized)?)
}
