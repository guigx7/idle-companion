use crate::Millis;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use ts_rs::TS;

/// How a value reached the app. Shown to the player next to every section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DataSource {
    /// Observed by the browser connector while the player used the game.
    Live,
    /// Imported from a file supplied by the player.
    Import,
    /// Typed by the player.
    Manual,
    /// Synthetic data. Never mixed with real profiles.
    Demo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Completeness {
    Complete,
    Partial,
}

/// Untrusted input, exactly as delivered by a connector or an import file.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawSnapshot {
    pub game_id: String,
    pub schema_version: u32,
    /// Opaque account key, already pseudonymised by the connector.
    pub account_key: String,
    #[serde(default)]
    pub display_name: Option<String>,
    /// Unique per message; replays are ignored.
    pub event_id: String,
    pub captured_at: Millis,
    pub source: DataSource,
    pub sections: BTreeMap<String, Value>,
}

/// One independently ageing slice of player state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Section {
    #[ts(type = "number")]
    pub observed_at: Millis,
    pub source: DataSource,
    pub completeness: Completeness,
    #[ts(type = "unknown")]
    pub data: Value,
}

/// Cumulative counters of one activity. Upserted by `(actor, started_at)`, so replays never add up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActivitySession {
    pub actor_id: String,
    pub place_id: String,
    #[ts(type = "number")]
    pub started_at: Millis,
    #[ts(type = "number")]
    pub last_at: Millis,
    pub metrics: BTreeMap<String, f64>,
    /// Conditions that make sessions comparable (level, power...).
    #[ts(type = "unknown")]
    pub context: Value,
    pub source: DataSource,
}

impl ActivitySession {
    pub fn hours(&self) -> f64 {
        (self.last_at - self.started_at).max(0) as f64 / 3_600_000.0
    }

    pub fn per_hour(&self, metric: &str) -> Option<f64> {
        let hours = self.hours();
        (hours > 0.0)
            .then(|| self.metrics.get(metric).map(|v| v / hours))
            .flatten()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedSnapshot {
    pub game_id: String,
    pub account_key: String,
    pub display_name: Option<String>,
    pub event_id: String,
    pub captured_at: Millis,
    pub source: DataSource,
    pub sections: BTreeMap<String, Section>,
    pub sessions: Vec<ActivitySession>,
    /// Fields that were present but not understood. Surfaced in the Connection Inspector.
    pub warnings: Vec<String>,
}
