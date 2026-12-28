//! Everything the interface can ask for, independent from the desktop shell and from any game.

use idle_advisor::AdvisorError;
use idle_core::*;
use idle_knowledge::{Collected, Pictures};
use idle_storage::{KnowledgeInfo, Storage, StorageError};
use idle_sync::SyncError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use ts_rs::TS;

const EVENTS_SHOWN: u32 = 50;
const LOGS_SHOWN: u32 = 200;
const SEARCH_RESULTS: u32 = 40;
const DAY_MS: Millis = 86_400_000;
const PICTURE_RETRY_MS: Millis = 600_000;
/// Preference with the number of days hunts are kept. Absent or `0` keeps everything.
const RETENTION_KEY: &str = "sessionRetentionDays";
/// Preference that silences system notifications when `off`.
const NOTIFICATIONS_KEY: &str = "notifications";
/// A profile the game stopped updating has nothing new to announce.
const ACTIVE_MS: Millis = 10 * 60_000;

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(
    tag = "command",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum Request {
    Games,
    Profiles,
    Recommendations {
        profile_id: String,
    },
    SetRecommendationState {
        profile_id: String,
        id: String,
        state: RecommendationState,
    },
    /// A game-specific, read-only screen model.
    View {
        profile_id: String,
        name: String,
        #[serde(default)]
        #[ts(type = "unknown")]
        params: Value,
    },
    Coverage {
        profile_id: String,
    },
    Events {
        profile_id: String,
    },
    SetGoals {
        profile_id: String,
        goals: Goals,
    },
    /// Values typed by the player, validated by the game module like any other data.
    SaveManual {
        profile_id: String,
        section: String,
        #[ts(type = "unknown")]
        data: Value,
    },
    Import {
        text: String,
    },
    Export {
        profile_id: String,
    },
    DeleteProfile {
        profile_id: String,
    },
    StartDemo {
        game_id: String,
    },
    Knowledge {
        game_id: String,
    },
    SearchKnowledge {
        game_id: String,
        query: String,
    },
    Logs,
    Preference {
        key: String,
    },
    SetPreference {
        key: String,
        value: String,
    },
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Game {
    pub descriptor: GameDescriptor,
    pub capabilities: GameCapabilities,
}

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Sync(#[from] SyncError),
    #[error(transparent)]
    Advisor(#[from] AdvisorError),
    #[error("unknown game: {0}")]
    UnknownGame(String),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

impl ServiceError {
    /// Text for the player: what happened and what to do.
    pub fn message(&self) -> String {
        use ServiceError as E;
        match self {
            E::Storage(StorageError::ProfileNotFound) => {
                "Este perfil não existe mais. Escolha outro no topo da tela.".into()
            }
            E::Storage(StorageError::NewerSchema) => {
                "Os dados foram criados por uma versão mais nova do app. Atualize o Idle Companion."
                    .into()
            }
            E::Storage(_) => {
                "Não foi possível ler ou gravar os dados locais. Confira o espaço em disco.".into()
            }
            E::Sync(SyncError::TooLarge(_)) => "O arquivo é grande demais.".into(),
            E::Sync(SyncError::Malformed(_)) => {
                "O arquivo não é uma exportação válida do Idle Companion.".into()
            }
            E::Sync(SyncError::Demo) => {
                "O perfil de demonstração não pode ser exportado nem importado.".into()
            }
            E::Sync(SyncError::Game(GameError::UnsupportedSchema { found, supported })) => {
                format!("Formato {found} não suportado: este app lê o formato {supported}.")
            }
            E::Sync(SyncError::UnknownGame(id)) | E::UnknownGame(id) => {
                format!("Este app não conhece o jogo {id}.")
            }
            E::Sync(_) => "Os dados foram recusados: há valores fora do formato esperado.".into(),
            E::Advisor(_) => "Não foi possível calcular esta tela com os dados atuais.".into(),
            E::Json(_) => "Não foi possível montar a resposta.".into(),
        }
    }
}

type Result<T> = std::result::Result<T, ServiceError>;

pub struct Service {
    registry: GameRegistry,
    storage: Mutex<Storage>,
    /// Active ruleset per game: large, and replaced only by a sync.
    knowledge: Mutex<HashMap<String, Arc<KnowledgeSet>>>,
    pictures: Pictures,
    /// Pictures that failed, so a missing one is not requested on every render.
    missing: Mutex<HashMap<PathBuf, Millis>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn json<T: Serialize>(value: &T) -> serde_json::Result<Value> {
    serde_json::to_value(value)
}

fn is_file_name(text: &str) -> bool {
    (1..=80).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Written aside first, so an interrupted write never leaves a broken picture behind.
fn save_file(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let partial = file.with_extension("partial");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(partial, file)
}

impl Service {
    pub fn new(registry: GameRegistry, storage: Storage) -> Self {
        Self {
            registry,
            storage: Mutex::new(storage),
            knowledge: Mutex::default(),
            pictures: Pictures::default(),
            missing: Mutex::default(),
        }
    }

    /// Applies the history limit chosen by the player.
    pub fn prune(&self) -> Result<()> {
        let storage = lock(&self.storage);
        let days = storage
            .preference(RETENTION_KEY)?
            .and_then(|d| d.parse::<i64>().ok())
            .filter(|d| (1..=3650).contains(d));
        if let Some(days) = days {
            storage.prune_sessions(now_ms() - days * DAY_MS)?;
        }
        Ok(())
    }

    fn game(&self, id: &str) -> Result<&Arc<dyn GamePlugin>> {
        self.registry
            .get(id)
            .ok_or_else(|| ServiceError::UnknownGame(id.to_owned()))
    }

    fn knowledge(&self, game_id: &str) -> Result<Arc<KnowledgeSet>> {
        if let Some(set) = lock(&self.knowledge).get(game_id) {
            return Ok(set.clone());
        }
        let set = Arc::new(lock(&self.storage).knowledge(game_id)?);
        lock(&self.knowledge).insert(game_id.to_owned(), set.clone());
        Ok(set)
    }

    fn context(&self, profile_id: &str) -> Result<(&Arc<dyn GamePlugin>, AdvisorContext)> {
        let game_id = lock(&self.storage).profile(profile_id)?.game_id;
        let plugin = self.game(&game_id)?;
        let knowledge = self.knowledge(&game_id)?;
        let context = idle_advisor::load_context(&lock(&self.storage), profile_id, knowledge)?;
        Ok((plugin, context))
    }

    /// Changes whenever another process (the browser bridge) stores something.
    pub fn data_version(&self) -> Result<i64> {
        Ok(lock(&self.storage).data_version()?)
    }

    /// Open advice of the profile being played, most important first. `None` when nobody plays.
    pub fn current_advice(&self) -> Result<Option<Vec<Recommendation>>> {
        let since = now_ms() - ACTIVE_MS;
        let profiles = lock(&self.storage).profiles()?;
        let playing = profiles
            .into_iter()
            .filter(|p| !p.is_demo && p.last_seen_at >= since)
            .max_by_key(|p| p.last_seen_at);
        let Some(profile) = playing else {
            return Ok(None);
        };
        let (plugin, context) = self.context(&profile.id)?;
        let fresh = idle_advisor::evaluate(plugin.as_ref(), &context)?;
        let tracked = lock(&self.storage).sync_recommendations(&profile.id, &fresh)?;
        Ok(Some(
            tracked
                .into_iter()
                .filter(|t| t.state == RecommendationState::Open)
                .map(|t| t.recommendation)
                .collect(),
        ))
    }

    pub fn notifies(&self) -> bool {
        let choice = lock(&self.storage).preference(NOTIFICATIONS_KEY);
        choice.is_ok_and(|v| v.as_deref() != Some("off"))
    }

    pub fn log(&self, level: &str, scope: &str, message: &str) {
        let _ = lock(&self.storage).log(level, scope, message);
    }

    pub fn handle(&self, request: Request) -> Result<Value> {
        Ok(match request {
            Request::Games => json(
                &self
                    .registry
                    .iter()
                    .map(|g| Game {
                        descriptor: g.descriptor(),
                        capabilities: g.capabilities(),
                    })
                    .collect::<Vec<_>>(),
            )?,
            Request::Profiles => json(&lock(&self.storage).profiles()?)?,
            Request::Recommendations { profile_id } => {
                let (plugin, context) = self.context(&profile_id)?;
                let fresh = idle_advisor::evaluate(plugin.as_ref(), &context)?;
                json(&lock(&self.storage).sync_recommendations(&profile_id, &fresh)?)?
            }
            Request::SetRecommendationState {
                profile_id,
                id,
                state,
            } => json(&lock(&self.storage).set_recommendation_state(&profile_id, &id, state)?)?,
            Request::View {
                profile_id,
                name,
                params,
            } => {
                let (plugin, context) = self.context(&profile_id)?;
                plugin
                    .view(&name, &context, &params)
                    .map_err(AdvisorError::from)?
            }
            Request::Coverage { profile_id } => {
                let (plugin, context) = self.context(&profile_id)?;
                json(&plugin.coverage(&context))?
            }
            Request::Events { profile_id } => {
                json(&lock(&self.storage).events(&profile_id, EVENTS_SHOWN)?)?
            }
            Request::SetGoals { profile_id, goals } => {
                json(&lock(&self.storage).set_goals(&profile_id, &goals)?)?
            }
            Request::SaveManual {
                profile_id,
                section,
                data,
            } => {
                let mut storage = lock(&self.storage);
                let profile = storage.profile(&profile_id)?;
                let now = now_ms();
                let raw = RawSnapshot {
                    schema_version: self.game(&profile.game_id)?.descriptor().snapshot_schema,
                    account_key: storage.account_key(&profile_id)?,
                    display_name: None,
                    event_id: format!("manual-{now}"),
                    captured_at: now,
                    source: DataSource::Manual,
                    sections: [(section, data)].into(),
                    game_id: profile.game_id,
                };
                idle_sync::ingest(&self.registry, &mut storage, &raw, &[DataSource::Manual])?;
                Value::Null
            }
            Request::Import { text } => json(&idle_sync::import(
                &self.registry,
                &mut lock(&self.storage),
                &text,
            )?)?,
            Request::Export { profile_id } => json(&idle_sync::export(
                &self.registry,
                &lock(&self.storage),
                &profile_id,
            )?)?,
            Request::DeleteProfile { profile_id } => {
                json(&lock(&self.storage).delete_profile(&profile_id)?)?
            }
            Request::StartDemo { game_id } => json(&self.start_demo(&game_id)?)?,
            Request::Knowledge { game_id } => json(&lock(&self.storage).knowledge_info(&game_id)?)?,
            Request::SearchKnowledge { game_id, query } => {
                json(&lock(&self.storage).search_knowledge(&game_id, &query, SEARCH_RESULTS)?)?
            }
            Request::Logs => json(&lock(&self.storage).logs(LOGS_SHOWN)?)?,
            Request::Preference { key } => json(&lock(&self.storage).preference(&key)?)?,
            Request::SetPreference { key, value } => {
                lock(&self.storage).set_preference(&key, &value)?;
                self.prune()?;
                Value::Null
            }
        })
    }

    /// Always rebuilt, so its relative times make sense.
    fn start_demo(&self, game_id: &str) -> Result<Option<String>> {
        let snapshots = self.game(game_id)?.demo_snapshots(now_ms());
        let mut storage = lock(&self.storage);
        if let Some(first) = snapshots.first() {
            storage.delete_profile(&stable_id(&[&first.game_id, &first.account_key]))?;
        }
        let mut profile = None;
        for raw in &snapshots {
            use idle_storage::Ingest::*;
            let (Applied { profile_id } | Duplicate { profile_id }) =
                idle_sync::ingest(&self.registry, &mut storage, raw, &[DataSource::Demo])?;
            profile = Some(profile_id);
        }
        Ok(profile)
    }

    /// Local copy of a game picture (`kind/name`), downloaded from the game's public source the
    /// first time it is shown.
    pub async fn picture(&self, folder: &Path, game_id: &str, key: &str) -> Option<PathBuf> {
        let plugin = self.game(game_id).ok()?.clone();
        let provider = plugin.knowledge_provider()?;
        let (kind, name) = key.split_once('/')?;
        if !is_file_name(kind) || !is_file_name(name) {
            return None;
        }
        let url = provider.picture_url(kind, name)?;
        let file = folder
            .join(game_id)
            .join(kind)
            .join(name)
            .with_extension("png");
        if file.is_file() {
            return Some(file);
        }
        let failed = lock(&self.missing).get(&file).copied();
        if failed.is_some_and(|at| now_ms() - at < PICTURE_RETRY_MS) {
            return None;
        }
        let saved = match self.pictures.download(provider.host(), &url).await {
            Ok(bytes) => save_file(&file, &bytes).map_err(|e| e.to_string()),
            Err(error) => Err(error.to_string()),
        };
        match saved {
            Ok(()) => Some(file),
            Err(_) => {
                lock(&self.missing).insert(file, now_ms());
                None
            }
        }
    }

    /// Downloads a new ruleset. The current one stays active until the new one is complete.
    pub async fn sync_knowledge(
        &self,
        game_id: &str,
        progress: impl Fn(u32, u32) + Send + Sync + 'static,
    ) -> std::result::Result<Option<KnowledgeInfo>, String> {
        let plugin = self.game(game_id).map_err(|e| e.message())?.clone();
        let Some(provider) = plugin.knowledge_provider() else {
            return Err("Este jogo não tem uma base pública configurada.".into());
        };
        let result = idle_knowledge::collect(provider, progress).await;
        let Collected { set, coverage } = result.map_err(|e| {
            self.log("error", "knowledge", &e.to_string());
            "Não foi possível baixar a base completa. A versão anterior continua em uso. Confira a internet e tente de novo.".to_owned()
        })?;
        let save = || -> Result<Option<KnowledgeInfo>> {
            let mut storage = lock(&self.storage);
            storage.save_knowledge(game_id, &set, &coverage)?;
            Ok(storage.knowledge_info(game_id)?)
        };
        let info = save().map_err(|e| e.message())?;
        lock(&self.knowledge).insert(game_id.to_owned(), Arc::new(set));
        Ok(info)
    }
}
