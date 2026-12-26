//! Shared, game-agnostic contracts.
//!
//! Nothing in this crate may know about a specific game. Universal concepts are typed; anything
//! game-specific travels as versioned JSON that only the owning plugin interprets.

mod knowledge;
mod plugin;
mod recommendation;
mod snapshot;

pub use knowledge::*;
pub use plugin::*;
pub use recommendation::*;
pub use snapshot::*;

/// Milliseconds since the Unix epoch.
pub type Millis = i64;

pub fn now_ms() -> Millis {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as Millis)
        .unwrap_or_default()
}

/// Short, stable, non-reversible id built from ordered parts.
pub fn stable_id(parts: &[&str]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize()[..12]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum GameError {
    #[error("invalid snapshot: {0}")]
    InvalidSnapshot(String),
    #[error("unsupported schema version {found} (supported: {supported})")]
    UnsupportedSchema { found: u32, supported: u32 },
    #[error("knowledge base unavailable: {0}")]
    Knowledge(String),
    #[error("not supported by this game: {0}")]
    Unsupported(String),
}
