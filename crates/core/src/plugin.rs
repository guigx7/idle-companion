use crate::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Capability {
    Roster,
    Inventory,
    Gear,
    Talents,
    Crafting,
    Combat,
    ActivityTracking,
    Resources,
    Quests,
    Market,
    Wiki,
    LiveSync,
    Import,
}

pub type GameCapabilities = BTreeSet<Capability>;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameDescriptor {
    pub id: String,
    pub name: String,
    pub website: String,
    pub knowledge_url: Option<String>,
    pub snapshot_schema: u32,
    pub ruleset: String,
    /// Objectives the player can pick, as `(id, label)`.
    pub objectives: Vec<(String, String)>,
}

/// Player preferences that change what "better" means.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Goals {
    pub objective: String,
    pub actor_objectives: BTreeMap<String, String>,
    pub priority_actors: Vec<String>,
    /// Resources the advisors must never plan to spend.
    pub reserves: BTreeMap<String, f64>,
    pub afk_hours: Option<f64>,
}

impl Goals {
    pub fn objective_for(&self, actor: &str) -> &str {
        self.actor_objectives
            .get(actor)
            .map(String::as_str)
            .filter(|o| !o.is_empty())
            .unwrap_or(&self.objective)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FieldCoverage {
    pub group: String,
    pub field: String,
    pub available: bool,
    #[ts(type = "number | null")]
    pub observed_at: Option<Millis>,
    pub source: Option<DataSource>,
    /// What to do, or why the field cannot be read.
    pub hint: String,
}

/// Everything an advisor may read. Always scoped to a single profile.
#[derive(Clone)]
pub struct AdvisorContext {
    pub profile_id: String,
    pub snapshot_id: String,
    pub sections: BTreeMap<String, Section>,
    pub sessions: Vec<ActivitySession>,
    pub goals: Goals,
    pub knowledge: Arc<KnowledgeSet>,
    pub now: Millis,
}

pub trait GamePlugin: Send + Sync {
    fn descriptor(&self) -> GameDescriptor;
    fn capabilities(&self) -> GameCapabilities;
    fn validate_snapshot(&self, snapshot: &RawSnapshot) -> Result<NormalizedSnapshot, GameError>;
    /// Adds sessions that only show up when comparing with what was already known.
    fn track(
        &self,
        _known: &BTreeMap<String, Section>,
        _recent: &[ActivitySession],
        _snapshot: &mut NormalizedSnapshot,
    ) {
    }
    fn recommend(&self, context: &AdvisorContext) -> Result<Vec<Recommendation>, GameError>;

    fn coverage(&self, _context: &AdvisorContext) -> Vec<FieldCoverage> {
        vec![]
    }
    /// Read-only view model for a game-specific screen.
    fn view(
        &self,
        name: &str,
        _context: &AdvisorContext,
        _params: &Value,
    ) -> Result<Value, GameError> {
        Err(GameError::Unsupported(name.to_owned()))
    }
    fn knowledge_provider(&self) -> Option<&dyn KnowledgeProvider> {
        None
    }
    /// Clearly synthetic data for demo mode.
    fn demo_snapshots(&self, _now: Millis) -> Vec<RawSnapshot> {
        vec![]
    }
}

/// Games compiled into the app. Registration is explicit; nothing is downloaded.
#[derive(Clone, Default)]
pub struct GameRegistry {
    games: BTreeMap<String, Arc<dyn GamePlugin>>,
}

impl GameRegistry {
    pub fn register(&mut self, plugin: Arc<dyn GamePlugin>) -> &mut Self {
        self.games.insert(plugin.descriptor().id, plugin);
        self
    }

    pub fn get(&self, id: &str) -> Option<&Arc<dyn GamePlugin>> {
        self.games.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Arc<dyn GamePlugin>> {
        self.games.values()
    }
}
