//! Generic advice pipeline: load context, ask the plugin, validate, track.

use idle_core::*;
use idle_storage::{Storage, StorageError};
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum AdvisorError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Game(#[from] GameError),
    #[error("game not registered: {0}")]
    UnknownGame(String),
}

const SESSIONS_CONSIDERED: u32 = 500;

pub fn load_context(
    storage: &Storage,
    profile_id: &str,
    knowledge: Arc<KnowledgeSet>,
) -> Result<AdvisorContext, AdvisorError> {
    let profile = storage.profile(profile_id)?;
    Ok(AdvisorContext {
        profile_id: profile.id,
        snapshot_id: profile.snapshot_id,
        sections: storage.sections(profile_id)?,
        sessions: storage.sessions(profile_id, SESSIONS_CONSIDERED)?,
        goals: profile.goals,
        knowledge,
        now: now_ms(),
    })
}

/// Runs the plugin and drops anything that breaks the shared contract.
pub fn evaluate(
    plugin: &dyn GamePlugin,
    context: &AdvisorContext,
) -> Result<Vec<Recommendation>, AdvisorError> {
    let game_id = plugin.descriptor().id;
    let mut out = plugin.recommend(context)?;
    out.retain(|r| {
        r.game_id == game_id
            && r.profile_id == context.profile_id
            && !r.steps.is_empty()
            && r.costs
                .iter()
                .all(|c| c.amount.is_finite() && c.amount >= 0.0)
    });
    out.sort_by(|a, b| {
        a.blockers
            .is_empty()
            .cmp(&b.blockers.is_empty())
            .reverse()
            .then(b.priority.cmp(&a.priority))
            .then(b.confidence.cmp(&a.confidence))
            .then(a.id.cmp(&b.id))
    });
    Ok(out)
}
