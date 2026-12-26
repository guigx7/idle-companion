CREATE TABLE profiles (
  id TEXT PRIMARY KEY,
  game_id TEXT NOT NULL,
  account_key TEXT NOT NULL,
  display_name TEXT NOT NULL,
  is_demo INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  last_seen_at INTEGER NOT NULL,
  snapshot_id TEXT NOT NULL DEFAULT '',
  goals TEXT NOT NULL DEFAULT '{}',
  UNIQUE (game_id, account_key)
) STRICT;

-- Current state: one row per section, each with its own age.
CREATE TABLE profile_sections (
  profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  section TEXT NOT NULL,
  observed_at INTEGER NOT NULL,
  source TEXT NOT NULL,
  completeness TEXT NOT NULL,
  data TEXT NOT NULL,
  PRIMARY KEY (profile_id, section)
) STRICT;

-- Ingested events: idempotency plus an audit trail of what each one carried.
CREATE TABLE snapshot_events (
  profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  event_id TEXT NOT NULL,
  captured_at INTEGER NOT NULL,
  received_at INTEGER NOT NULL,
  source TEXT NOT NULL,
  sections TEXT NOT NULL,
  warnings TEXT NOT NULL,
  PRIMARY KEY (profile_id, event_id)
) STRICT;
CREATE INDEX snapshot_events_time ON snapshot_events (profile_id, received_at DESC);

CREATE TABLE activity_sessions (
  profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  actor_id TEXT NOT NULL,
  place_id TEXT NOT NULL,
  started_at INTEGER NOT NULL,
  last_at INTEGER NOT NULL,
  metrics TEXT NOT NULL,
  context TEXT NOT NULL,
  source TEXT NOT NULL,
  PRIMARY KEY (profile_id, actor_id, started_at)
) STRICT;

CREATE TABLE recommendations (
  profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  id TEXT NOT NULL,
  state TEXT NOT NULL,
  updated_at INTEGER NOT NULL,
  body TEXT NOT NULL,
  PRIMARY KEY (profile_id, id)
) STRICT;

CREATE TABLE knowledge_versions (
  game_id TEXT NOT NULL,
  version TEXT NOT NULL,
  collected_at INTEGER NOT NULL,
  active INTEGER NOT NULL DEFAULT 0,
  coverage TEXT NOT NULL,
  PRIMARY KEY (game_id, version)
) STRICT;

CREATE TABLE knowledge_entities (
  game_id TEXT NOT NULL,
  version TEXT NOT NULL,
  kind TEXT NOT NULL,
  id TEXT NOT NULL,
  name TEXT NOT NULL,
  url TEXT NOT NULL,
  search_text TEXT NOT NULL,
  data TEXT NOT NULL,
  PRIMARY KEY (game_id, version, kind, id),
  FOREIGN KEY (game_id, version) REFERENCES knowledge_versions(game_id, version) ON DELETE CASCADE
) STRICT;

CREATE VIRTUAL TABLE knowledge_fts USING fts5 (
  game_id UNINDEXED, kind UNINDEXED, id UNINDEXED, name, body,
  tokenize = "unicode61 remove_diacritics 2"
);

CREATE TABLE app_log (
  at INTEGER NOT NULL,
  level TEXT NOT NULL,
  scope TEXT NOT NULL,
  message TEXT NOT NULL
) STRICT;

CREATE TABLE preferences (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
