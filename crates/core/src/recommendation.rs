use crate::Millis;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Category {
    Gear,
    Talent,
    Craft,
    Hunt,
    Progression,
    Inventory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Priority {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Confidence {
    InsufficientData,
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Evidence {
    Observed,
    Estimated,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Step {
    pub instruction: String,
    #[serde(default)]
    /// Ids the game module can illustrate: its own instances, or `kind/name` picture keys.
    pub entity_ids: Vec<String>,
    #[serde(default)]
    pub prerequisites: Vec<String>,
}

impl Step {
    pub fn new(instruction: impl Into<String>) -> Self {
        Self {
            instruction: instruction.into(),
            entity_ids: vec![],
            prerequisites: vec![],
        }
    }

    pub fn entity(mut self, id: impl Into<String>) -> Self {
        self.entity_ids.push(id.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Cost {
    pub resource_id: String,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Effect {
    pub metric: String,
    pub before: Option<f64>,
    pub after: Option<f64>,
    pub unit: String,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SourceRef {
    pub url: String,
    pub anchor: Option<String>,
    pub knowledge_version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Recommendation {
    /// Content-derived: the same advice keeps its id (and the player's feedback) across snapshots.
    pub id: String,
    pub game_id: String,
    pub profile_id: String,
    pub champion_ids: Vec<String>,
    pub category: Category,
    pub priority: Priority,
    pub title: String,
    pub reason: String,
    pub steps: Vec<Step>,
    pub objective: String,
    pub costs: Vec<Cost>,
    pub effects: Vec<Effect>,
    pub risks: Vec<String>,
    pub blockers: Vec<String>,
    pub confidence: Confidence,
    pub sources: Vec<SourceRef>,
    pub snapshot_id: String,
    pub rule_version: String,
    /// When the oldest data this advice depends on was observed.
    #[ts(type = "number")]
    pub data_observed_at: Millis,
    #[ts(type = "number")]
    pub generated_at: Millis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RecommendationState {
    Open,
    Done,
    Dismissed,
    Outdated,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrackedRecommendation {
    pub state: RecommendationState,
    pub recommendation: Recommendation,
}
