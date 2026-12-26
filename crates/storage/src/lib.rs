//! SQLite persistence shared by the desktop app and the native messaging host.
//!
//! Both processes open the same file in WAL mode. The app notices new data through
//! [`Storage::data_version`], so no port or socket is needed.

use idle_core::*;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MIGRATIONS: &[&str] = &[include_str!("schema.sql")];
const EVENTS_KEPT: i64 = 2_000;
const LOGS_KEPT: i64 = 1_000;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("corrupt stored value: {0}")]
    Json(#[from] serde_json::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("database was created by a newer version of the app")]
    NewerSchema,
    #[error("profile not found")]
    ProfileNotFound,
}

pub type Result<T> = std::result::Result<T, StorageError>;

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Profile {
    pub id: String,
    pub game_id: String,
    pub display_name: String,
    pub is_demo: bool,
    #[ts(type = "number")]
    pub created_at: Millis,
    #[ts(type = "number")]
    pub last_seen_at: Millis,
    pub snapshot_id: String,
    pub goals: Goals,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SyncEvent {
    #[ts(type = "number")]
    pub captured_at: Millis,
    #[ts(type = "number")]
    pub received_at: Millis,
    pub source: DataSource,
    pub sections: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeInfo {
    pub version: String,
    #[ts(type = "number")]
    pub collected_at: Millis,
    pub coverage: KnowledgeCoverage,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SearchHit {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub url: String,
    pub excerpt: String,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogEntry {
    #[ts(type = "number")]
    pub at: Millis,
    pub level: String,
    pub scope: String,
    pub message: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Ingest {
    Applied { profile_id: String },
    Duplicate { profile_id: String },
}

pub struct Storage {
    db: Connection,
}

/// Same location for the app and the native host.
pub fn default_database_path() -> Option<PathBuf> {
    if let Some(custom) = std::env::var_os("IDLE_COMPANION_DB") {
        return Some(PathBuf::from(custom));
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)?
    } else if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(home()?.join(".local/share")))?
    };
    Some(base.join("idle-companion").join("companion.db"))
}

/// Downloaded game pictures. Safe to delete: they are fetched again when needed.
pub fn default_pictures_path() -> Option<PathBuf> {
    Some(default_database_path()?.with_file_name("pictures"))
}

fn enum_text<T: Serialize>(value: &T) -> Result<String> {
    Ok(serde_json::to_value(value)?
        .as_str()
        .unwrap_or_default()
        .to_owned())
}

fn enum_from<T: DeserializeOwned>(text: String) -> Result<T> {
    Ok(serde_json::from_value(serde_json::Value::String(text))?)
}

impl Storage {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
            }
        }
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut db: Connection) -> Result<Self> {
        db.busy_timeout(Duration::from_secs(5))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        // The host and the app may start together, so versions are checked inside the write lock.
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let version: usize = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > MIGRATIONS.len() {
            return Err(StorageError::NewerSchema);
        }
        for migration in &MIGRATIONS[version..] {
            tx.execute_batch(migration)?;
        }
        tx.pragma_update(None, "user_version", MIGRATIONS.len())?;
        tx.commit()?;
        Ok(Self { db })
    }

    /// Changes whenever another process commits.
    pub fn data_version(&self) -> Result<i64> {
        Ok(self
            .db
            .pragma_query_value(None, "data_version", |r| r.get(0))?)
    }

    // ---- profiles ----

    fn profile_row(row: &Row) -> rusqlite::Result<(Profile, String)> {
        Ok((
            Profile {
                id: row.get(0)?,
                game_id: row.get(1)?,
                display_name: row.get(2)?,
                is_demo: row.get(3)?,
                created_at: row.get(4)?,
                last_seen_at: row.get(5)?,
                snapshot_id: row.get(6)?,
                goals: Goals::default(),
            },
            row.get(7)?,
        ))
    }

    const PROFILE_COLUMNS: &str =
        "id, game_id, display_name, is_demo, created_at, last_seen_at, snapshot_id, goals";

    pub fn profiles(&self) -> Result<Vec<Profile>> {
        let mut stmt = self.db.prepare(&format!(
            "SELECT {} FROM profiles ORDER BY is_demo, last_seen_at DESC",
            Self::PROFILE_COLUMNS
        ))?;
        let rows = stmt.query_map([], Self::profile_row)?;
        rows.map(|row| {
            let (mut profile, goals) = row?;
            profile.goals = serde_json::from_str(&goals)?;
            Ok(profile)
        })
        .collect()
    }

    pub fn profile(&self, id: &str) -> Result<Profile> {
        self.profiles()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or(StorageError::ProfileNotFound)
    }

    /// Pseudonymous key of the account, needed to add data to an existing profile.
    pub fn account_key(&self, profile_id: &str) -> Result<String> {
        self.db
            .query_row(
                "SELECT account_key FROM profiles WHERE id = ?1",
                [profile_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StorageError::ProfileNotFound)
    }

    pub fn set_goals(&self, profile_id: &str, goals: &Goals) -> Result<()> {
        let changed = self.db.execute(
            "UPDATE profiles SET goals = ?2 WHERE id = ?1",
            params![profile_id, serde_json::to_string(goals)?],
        )?;
        if changed == 0 {
            return Err(StorageError::ProfileNotFound);
        }
        Ok(())
    }

    pub fn delete_profile(&self, profile_id: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM profiles WHERE id = ?1", [profile_id])?;
        Ok(())
    }

    // ---- snapshots ----

    /// Applies a snapshot in one transaction. Replays are ignored, and an older observation never
    /// overwrites a newer one, so out-of-order delivery is safe.
    pub fn apply_snapshot(&mut self, snapshot: &NormalizedSnapshot) -> Result<Ingest> {
        let profile_id = stable_id(&[&snapshot.game_id, &snapshot.account_key]);
        let now = now_ms();
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO profiles (id, game_id, account_key, display_name, is_demo, created_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT DO NOTHING",
            params![
                profile_id,
                snapshot.game_id,
                snapshot.account_key,
                snapshot.display_name.as_deref().unwrap_or("Perfil"),
                snapshot.source == DataSource::Demo,
                now,
                snapshot.captured_at
            ],
        )?;
        let fresh = tx.execute(
            "INSERT INTO snapshot_events VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT DO NOTHING",
            params![
                profile_id,
                snapshot.event_id,
                snapshot.captured_at,
                now,
                enum_text(&snapshot.source)?,
                serde_json::to_string(&snapshot.sections.keys().collect::<Vec<_>>())?,
                serde_json::to_string(&snapshot.warnings)?
            ],
        )?;
        if fresh == 0 {
            return Ok(Ingest::Duplicate { profile_id });
        }
        for (name, section) in &snapshot.sections {
            tx.execute(
                "INSERT INTO profile_sections VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (profile_id, section) DO UPDATE SET
                   observed_at = excluded.observed_at, source = excluded.source,
                   completeness = excluded.completeness, data = excluded.data
                 WHERE excluded.observed_at >= profile_sections.observed_at",
                params![
                    profile_id,
                    name,
                    section.observed_at,
                    enum_text(&section.source)?,
                    enum_text(&section.completeness)?,
                    section.data.to_string()
                ],
            )?;
        }
        for session in &snapshot.sessions {
            tx.execute(
                "INSERT INTO activity_sessions VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (profile_id, actor_id, started_at) DO UPDATE SET
                   last_at = excluded.last_at, metrics = excluded.metrics, context = excluded.context
                 WHERE excluded.last_at > activity_sessions.last_at",
                params![
                    profile_id,
                    session.actor_id,
                    session.place_id,
                    session.started_at,
                    session.last_at,
                    serde_json::to_string(&session.metrics)?,
                    session.context.to_string(),
                    enum_text(&session.source)?
                ],
            )?;
        }
        tx.execute(
            "UPDATE profiles SET last_seen_at = max(last_seen_at, ?2), snapshot_id = ?3,
               display_name = coalesce(?4, display_name) WHERE id = ?1",
            params![
                profile_id,
                snapshot.captured_at,
                stable_id(&[&profile_id, &snapshot.event_id]),
                snapshot.display_name
            ],
        )?;
        tx.execute(
            "DELETE FROM snapshot_events WHERE profile_id = ?1 AND event_id NOT IN (
               SELECT event_id FROM snapshot_events WHERE profile_id = ?1
               ORDER BY received_at DESC LIMIT ?2)",
            params![profile_id, EVENTS_KEPT],
        )?;
        tx.commit()?;
        Ok(Ingest::Applied { profile_id })
    }

    pub fn sections(&self, profile_id: &str) -> Result<BTreeMap<String, Section>> {
        let mut stmt = self.db.prepare(
            "SELECT section, observed_at, source, completeness, data
             FROM profile_sections WHERE profile_id = ?1",
        )?;
        let mut rows = stmt.query([profile_id])?;
        let mut out = BTreeMap::new();
        while let Some(row) = rows.next()? {
            out.insert(
                row.get(0)?,
                Section {
                    observed_at: row.get(1)?,
                    source: enum_from(row.get(2)?)?,
                    completeness: enum_from(row.get(3)?)?,
                    data: serde_json::from_str(&row.get::<_, String>(4)?)?,
                },
            );
        }
        Ok(out)
    }

    pub fn sessions(&self, profile_id: &str, limit: u32) -> Result<Vec<ActivitySession>> {
        let mut stmt = self.db.prepare(
            "SELECT actor_id, place_id, started_at, last_at, metrics, context, source
             FROM activity_sessions WHERE profile_id = ?1 ORDER BY last_at DESC LIMIT ?2",
        )?;
        let mut rows = stmt.query(params![profile_id, limit])?;
        let mut out = vec![];
        while let Some(row) = rows.next()? {
            out.push(ActivitySession {
                actor_id: row.get(0)?,
                place_id: row.get(1)?,
                started_at: row.get(2)?,
                last_at: row.get(3)?,
                metrics: serde_json::from_str(&row.get::<_, String>(4)?)?,
                context: serde_json::from_str(&row.get::<_, String>(5)?)?,
                source: enum_from(row.get(6)?)?,
            });
        }
        Ok(out)
    }

    pub fn events(&self, profile_id: &str, limit: u32) -> Result<Vec<SyncEvent>> {
        let mut stmt = self.db.prepare(
            "SELECT captured_at, received_at, source, sections, warnings
             FROM snapshot_events WHERE profile_id = ?1 ORDER BY received_at DESC LIMIT ?2",
        )?;
        let mut rows = stmt.query(params![profile_id, limit])?;
        let mut out = vec![];
        while let Some(row) = rows.next()? {
            out.push(SyncEvent {
                captured_at: row.get(0)?,
                received_at: row.get(1)?,
                source: enum_from(row.get(2)?)?,
                sections: serde_json::from_str(&row.get::<_, String>(3)?)?,
                warnings: serde_json::from_str(&row.get::<_, String>(4)?)?,
            });
        }
        Ok(out)
    }

    pub fn prune_sessions(&self, before: Millis) -> Result<usize> {
        Ok(self
            .db
            .execute("DELETE FROM activity_sessions WHERE last_at < ?1", [before])?)
    }

    // ---- recommendations ----

    /// Replaces the open set. The player's `done`/`dismissed` choices survive while the same advice
    /// keeps being produced; advice that is no longer produced becomes `outdated`.
    pub fn sync_recommendations(
        &mut self,
        profile_id: &str,
        fresh: &[Recommendation],
    ) -> Result<Vec<TrackedRecommendation>> {
        let now = now_ms();
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE recommendations SET state = 'outdated', updated_at = ?2
             WHERE profile_id = ?1 AND state IN ('open', 'blocked')",
            params![profile_id, now],
        )?;
        let mut out = vec![];
        for rec in fresh {
            let kept: Option<String> = tx
                .query_row(
                    "SELECT state FROM recommendations WHERE profile_id = ?1 AND id = ?2
                     AND state IN ('done', 'dismissed')",
                    params![profile_id, rec.id],
                    |r| r.get(0),
                )
                .optional()?;
            let state = match kept {
                Some(text) => enum_from(text)?,
                None if rec.blockers.is_empty() => RecommendationState::Open,
                None => RecommendationState::Blocked,
            };
            tx.execute(
                "INSERT INTO recommendations VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (profile_id, id) DO UPDATE SET
                   state = excluded.state, updated_at = excluded.updated_at, body = excluded.body",
                params![
                    profile_id,
                    rec.id,
                    enum_text(&state)?,
                    now,
                    serde_json::to_string(rec)?
                ],
            )?;
            out.push(TrackedRecommendation {
                state,
                recommendation: rec.clone(),
            });
        }
        tx.execute(
            "DELETE FROM recommendations WHERE state = 'outdated' AND updated_at < ?1",
            [now - 7 * 86_400_000],
        )?;
        tx.commit()?;
        Ok(out)
    }

    pub fn set_recommendation_state(
        &self,
        profile_id: &str,
        id: &str,
        state: RecommendationState,
    ) -> Result<()> {
        self.db.execute(
            "UPDATE recommendations SET state = ?3, updated_at = ?4 WHERE profile_id = ?1 AND id = ?2",
            params![profile_id, id, enum_text(&state)?, now_ms()],
        )?;
        Ok(())
    }

    // ---- knowledge ----

    /// Stores and activates a ruleset atomically, keeping the previous one for comparison.
    pub fn save_knowledge(
        &mut self,
        game_id: &str,
        set: &KnowledgeSet,
        coverage: &KnowledgeCoverage,
    ) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "DELETE FROM knowledge_versions WHERE game_id = ?1 AND (version = ?2 OR active = 0)",
            params![game_id, set.version],
        )?;
        tx.execute(
            "UPDATE knowledge_versions SET active = 0 WHERE game_id = ?1",
            [game_id],
        )?;
        tx.execute(
            "INSERT INTO knowledge_versions VALUES (?1, ?2, ?3, 1, ?4)",
            params![
                game_id,
                set.version,
                set.collected_at,
                serde_json::to_string(coverage)?
            ],
        )?;
        tx.execute("DELETE FROM knowledge_fts WHERE game_id = ?1", [game_id])?;
        {
            let mut entity = tx.prepare(
                "INSERT INTO knowledge_entities VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            let mut fts = tx.prepare("INSERT INTO knowledge_fts VALUES (?1, ?2, ?3, ?4, ?5)")?;
            for e in &set.entities {
                entity.execute(params![
                    game_id,
                    set.version,
                    e.kind,
                    e.id,
                    e.name,
                    e.url,
                    e.search_text,
                    e.data.to_string()
                ])?;
                fts.execute(params![game_id, e.kind, e.id, e.name, e.search_text])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn knowledge_info(&self, game_id: &str) -> Result<Option<KnowledgeInfo>> {
        let row: Option<(String, Millis, String)> = self
            .db
            .query_row(
                "SELECT version, collected_at, coverage FROM knowledge_versions
                 WHERE game_id = ?1 AND active = 1",
                [game_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        row.map(|(version, collected_at, coverage)| {
            Ok(KnowledgeInfo {
                version,
                collected_at,
                coverage: serde_json::from_str(&coverage)?,
            })
        })
        .transpose()
    }

    pub fn knowledge(&self, game_id: &str) -> Result<KnowledgeSet> {
        let Some(info) = self.knowledge_info(game_id)? else {
            return Ok(KnowledgeSet::default());
        };
        let mut stmt = self.db.prepare(
            "SELECT kind, id, name, url, search_text, data FROM knowledge_entities
             WHERE game_id = ?1 AND version = ?2 ORDER BY rowid",
        )?;
        let mut rows = stmt.query(params![game_id, info.version])?;
        let mut entities = vec![];
        while let Some(row) = rows.next()? {
            entities.push(KnowledgeEntity {
                kind: row.get(0)?,
                id: row.get(1)?,
                name: row.get(2)?,
                url: row.get(3)?,
                search_text: row.get(4)?,
                data: serde_json::from_str(&row.get::<_, String>(5)?)?,
            });
        }
        Ok(KnowledgeSet {
            version: info.version,
            collected_at: info.collected_at,
            entities,
        })
    }

    pub fn search_knowledge(
        &self,
        game_id: &str,
        query: &str,
        limit: u32,
    ) -> Result<Vec<SearchHit>> {
        // Each term is quoted, so FTS operators in user input are inert.
        let expression = query
            .split_whitespace()
            .take(8)
            .map(|t| format!("\"{}\"*", t.replace('"', "")))
            .collect::<Vec<_>>()
            .join(" ");
        if expression.is_empty() {
            return Ok(vec![]);
        }
        let mut stmt = self.db.prepare(
            "SELECT f.kind, f.id, f.name, e.url, snippet(knowledge_fts, 4, '', '', '…', 24)
             FROM knowledge_fts f
             JOIN knowledge_versions v ON v.game_id = f.game_id AND v.active = 1
             JOIN knowledge_entities e ON e.game_id = f.game_id AND e.version = v.version
               AND e.kind = f.kind AND e.id = f.id
             WHERE knowledge_fts MATCH ?1 AND f.game_id = ?2
             ORDER BY bm25(knowledge_fts, 0, 0, 0, 8, 1) LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![expression, game_id, limit], |r| {
            Ok(SearchHit {
                kind: r.get(0)?,
                id: r.get(1)?,
                name: r.get(2)?,
                url: r.get(3)?,
                excerpt: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // ---- preferences and log ----

    pub fn preference(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .db
            .query_row("SELECT value FROM preferences WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn set_preference(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO preferences VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    /// Callers must not pass payloads or personal data.
    pub fn log(&self, level: &str, scope: &str, message: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO app_log VALUES (?1, ?2, ?3, ?4)",
            params![now_ms(), level, scope, message],
        )?;
        self.db.execute(
            "DELETE FROM app_log WHERE rowid <= (SELECT max(rowid) FROM app_log) - ?1",
            [LOGS_KEPT],
        )?;
        Ok(())
    }

    pub fn logs(&self, limit: u32) -> Result<Vec<LogEntry>> {
        let mut stmt = self.db.prepare(
            "SELECT at, level, scope, message FROM app_log ORDER BY rowid DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            Ok(LogEntry {
                at: r.get(0)?,
                level: r.get(1)?,
                scope: r.get(2)?,
                message: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn snapshot(account: &str, event: &str, at: Millis, gold: i64) -> NormalizedSnapshot {
        NormalizedSnapshot {
            game_id: "test".into(),
            account_key: account.into(),
            display_name: Some(account.into()),
            event_id: event.into(),
            captured_at: at,
            source: DataSource::Live,
            sections: BTreeMap::from([(
                "account".into(),
                Section {
                    observed_at: at,
                    source: DataSource::Live,
                    completeness: Completeness::Complete,
                    data: json!({ "gold": gold }),
                },
            )]),
            sessions: vec![ActivitySession {
                actor_id: "a".into(),
                place_id: "z".into(),
                started_at: 0,
                last_at: at,
                metrics: BTreeMap::from([("xp".into(), at as f64)]),
                context: json!({}),
                source: DataSource::Live,
            }],
            warnings: vec![],
        }
    }

    fn id(ingest: Ingest) -> String {
        match ingest {
            Ingest::Applied { profile_id } | Ingest::Duplicate { profile_id } => profile_id,
        }
    }

    #[test]
    fn duplicates_and_out_of_order_events_do_not_corrupt_state() {
        let mut db = Storage::in_memory().unwrap();
        let profile = id(db.apply_snapshot(&snapshot("p", "2", 200, 20)).unwrap());
        assert!(matches!(
            db.apply_snapshot(&snapshot("p", "2", 200, 999)).unwrap(),
            Ingest::Duplicate { .. }
        ));
        db.apply_snapshot(&snapshot("p", "1", 100, 10)).unwrap();
        assert_eq!(
            db.sections(&profile).unwrap()["account"].data["gold"],
            json!(20)
        );
        let sessions = db.sessions(&profile, 10).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].metrics["xp"], 200.0);
    }

    #[test]
    fn accounts_are_isolated_and_deletable() {
        let mut db = Storage::in_memory().unwrap();
        let a = id(db.apply_snapshot(&snapshot("a", "1", 1, 1)).unwrap());
        let b = id(db.apply_snapshot(&snapshot("b", "1", 1, 2)).unwrap());
        assert_ne!(a, b);
        db.delete_profile(&a).unwrap();
        assert!(db.sections(&a).unwrap().is_empty());
        assert_eq!(db.sections(&b).unwrap()["account"].data["gold"], json!(2));
    }

    #[test]
    fn search_treats_operators_as_text() {
        let mut db = Storage::in_memory().unwrap();
        let set = KnowledgeSet {
            version: "v1".into(),
            collected_at: 1,
            entities: vec![KnowledgeEntity {
                kind: "item".into(),
                id: "x".into(),
                name: "Poção Mágica".into(),
                url: "https://example.test".into(),
                search_text: "restaura vida".into(),
                data: json!({}),
            }],
        };
        db.save_knowledge("test", &set, &Default::default())
            .unwrap();
        assert_eq!(db.search_knowledge("test", "pocao", 5).unwrap().len(), 1);
        assert!(
            db.search_knowledge("test", "\" OR NEAR(", 5)
                .unwrap()
                .is_empty()
        );
        assert!(db.search_knowledge("other", "pocao", 5).unwrap().is_empty());
    }
}
