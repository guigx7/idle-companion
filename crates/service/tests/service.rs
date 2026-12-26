//! Cross-module behaviour: a second game, account isolation, imports and hostile input.

use game_legends_idle::LegendsIdle;
use idle_core::*;
use idle_service::{Request, Service};
use idle_storage::Storage;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The smallest possible second game. It shares nothing with Legends Idle.
struct CookieIdle;

impl GamePlugin for CookieIdle {
    fn descriptor(&self) -> GameDescriptor {
        GameDescriptor {
            id: "cookie-idle".into(),
            name: "Cookie Idle".into(),
            website: "https://example.test".into(),
            knowledge_url: None,
            snapshot_schema: 3,
            ruleset: "cookie-1".into(),
            objectives: vec![("cookies".into(), "Biscoitos".into())],
        }
    }
    fn capabilities(&self) -> GameCapabilities {
        [Capability::Resources, Capability::Import].into()
    }
    fn validate_snapshot(&self, raw: &RawSnapshot) -> Result<NormalizedSnapshot, GameError> {
        if raw.schema_version != 3 {
            return Err(GameError::UnsupportedSchema {
                found: raw.schema_version,
                supported: 3,
            });
        }
        let sections: BTreeMap<_, _> = raw
            .sections
            .iter()
            .filter(|(_, v)| v.get("cookies").is_some_and(Value::is_u64))
            .map(|(k, v)| {
                (
                    k.clone(),
                    Section {
                        observed_at: raw.captured_at,
                        source: raw.source,
                        completeness: Completeness::Complete,
                        data: v.clone(),
                    },
                )
            })
            .collect();
        if sections.is_empty() {
            return Err(GameError::Unsupported("no cookies".into()));
        }
        Ok(NormalizedSnapshot {
            game_id: raw.game_id.clone(),
            account_key: raw.account_key.clone(),
            display_name: raw.display_name.clone(),
            event_id: raw.event_id.clone(),
            captured_at: raw.captured_at,
            source: raw.source,
            sections,
            sessions: vec![],
            warnings: vec![],
        })
    }
    fn recommend(&self, context: &AdvisorContext) -> Result<Vec<Recommendation>, GameError> {
        let cookies = context.sections["jar"].data["cookies"]
            .as_u64()
            .unwrap_or(0);
        let rec = |title: &str, profile: &str| Recommendation {
            id: stable_id(&[profile, title]),
            game_id: "cookie-idle".into(),
            profile_id: profile.into(),
            champion_ids: vec![],
            category: Category::Progression,
            priority: Priority::Medium,
            title: title.into(),
            reason: format!("{cookies} biscoitos"),
            steps: vec![Step::new("Compre uma avó.")],
            objective: "Biscoitos".into(),
            costs: vec![],
            effects: vec![],
            risks: vec![],
            blockers: vec![],
            confidence: Confidence::High,
            sources: vec![],
            snapshot_id: context.snapshot_id.clone(),
            rule_version: "cookie-1".into(),
            data_observed_at: context.now,
            generated_at: context.now,
        };
        // The second one breaks the contract: another profile. The core must drop it.
        Ok(vec![
            rec("Avó", &context.profile_id),
            rec("Intruso", "someone-else"),
        ])
    }
}

fn service() -> Service {
    let mut registry = GameRegistry::default();
    registry
        .register(Arc::new(LegendsIdle::default()))
        .register(Arc::new(CookieIdle));
    Service::new(registry, Storage::in_memory().unwrap())
}

fn ask(service: &Service, request: Value) -> Value {
    service
        .handle(serde_json::from_value(request).unwrap())
        .unwrap()
}

fn refused(service: &Service, request: Value) -> String {
    service
        .handle(serde_json::from_value(request).unwrap())
        .unwrap_err()
        .message()
}

fn import(service: &Service, snapshot: Value) -> String {
    let text = snapshot.to_string();
    ask(service, json!({ "command": "import", "text": text }))
        .as_str()
        .unwrap()
        .to_owned()
}

fn jar(account: &str, at: Millis, cookies: u64) -> Value {
    json!({ "gameId": "cookie-idle", "schemaVersion": 3, "accountKey": account, "eventId": "x",
            "capturedAt": at, "source": "live", "sections": { "jar": { "cookies": cookies } } })
}

#[test]
fn a_second_game_needs_no_change_in_the_core() {
    let s = service();
    assert_eq!(
        ask(&s, json!({ "command": "games" }))
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let profile = import(&s, jar("me", 1000, 7));
    let recs = ask(
        &s,
        json!({ "command": "recommendations", "profileId": profile }),
    );
    assert_eq!(recs.as_array().unwrap().len(), 1);
    assert_eq!(recs[0]["recommendation"]["reason"], "7 biscoitos");
    // The same account key in two games is two profiles.
    let demo = ask(
        &s,
        json!({ "command": "startDemo", "gameId": "legends-idle" }),
    );
    assert_ne!(demo.as_str().unwrap(), profile);
    assert_eq!(
        ask(&s, json!({ "command": "profiles" }))
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn late_and_repeated_data_never_rolls_back() {
    let s = service();
    let profile = import(&s, jar("me", 2000, 20));
    assert_eq!(import(&s, jar("me", 1000, 10)), profile);
    assert_eq!(import(&s, jar("me", 2000, 20)), profile);
    let recs = ask(
        &s,
        json!({ "command": "recommendations", "profileId": profile }),
    );
    assert_eq!(recs[0]["recommendation"]["reason"], "20 biscoitos");
    // Another account never sees it.
    let other = import(&s, jar("other", 1500, 1));
    let recs = ask(
        &s,
        json!({ "command": "recommendations", "profileId": other }),
    );
    assert_eq!(recs[0]["recommendation"]["reason"], "1 biscoitos");
}

#[test]
fn recommendation_feedback_survives_recalculation() {
    let s = service();
    let profile = import(&s, jar("me", 1000, 7));
    let list = json!({ "command": "recommendations", "profileId": profile });
    let id = ask(&s, list.clone())[0]["recommendation"]["id"].clone();
    ask(
        &s,
        json!({ "command": "setRecommendationState", "profileId": profile, "id": id, "state": "done" }),
    );
    import(&s, jar("me", 3000, 9));
    assert_eq!(ask(&s, list)[0]["state"], "done");
}

#[test]
fn invalid_imports_change_nothing() {
    let s = service();
    let future = now_ms() + 86_400_000;
    for bad in [
        "".to_owned(),
        "[]".into(),
        "<script>".into(),
        json!({ "format": "idle-companion-export", "version": 99 }).to_string(),
        jar("me", future, 1).to_string(),
        jar("", 1000, 1).to_string(),
        json!({ "gameId": "unknown", "schemaVersion": 1, "accountKey": "a", "eventId": "e",
                "capturedAt": 1, "source": "live", "sections": { "a": 1 } })
        .to_string(),
        json!({ "gameId": "legends-idle", "schemaVersion": 42, "accountKey": "a", "eventId": "e",
                "capturedAt": 1, "source": "live", "sections": { "champions": [] } })
        .to_string(),
    ] {
        assert!(!refused(&s, json!({ "command": "import", "text": bad })).is_empty());
    }
    assert!(
        ask(&s, json!({ "command": "profiles" }))
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        serde_json::from_value::<Request>(json!({ "command": "runShell", "text": "ls" })).is_err()
    );
}

#[test]
fn exports_round_trip_and_demo_stays_isolated() {
    let s = service();
    let now = now_ms();
    let profile = import(
        &s,
        json!({
            "gameId": "legends-idle", "schemaVersion": 1, "accountKey": "abc", "displayName": "Eu",
            "eventId": "e", "capturedAt": now, "source": "live",
            "sections": { "claim": {
                "team": [{ "championId": "yone", "slot": 1, "level": 5, "hunting": true, "focused": true, "zoneId": "mid-lane" }],
                "openSlots": 1,
                "character": { "championId": "yone", "level": 5, "gold": 10, "power": 3 },
                "idle": { "startedAt": now - 3_600_000, "settledUntil": now, "xpGained": 100, "goldGained": 5, "kills": 3, "zoneId": "mid-lane" }
            } }
        }),
    );
    let text = ask(&s, json!({ "command": "export", "profileId": profile }));
    let other = service();
    let copy = ask(&other, json!({ "command": "import", "text": text }));
    assert_eq!(copy.as_str().unwrap(), profile);
    let hunts = ask(
        &other,
        json!({ "command": "view", "profileId": profile, "name": "hunts" }),
    );
    assert_eq!(hunts["sessions"][0]["xpPerHour"], 100.0);
    assert_eq!(hunts["sessions"][0]["session"]["source"], "import");

    let demo = ask(
        &s,
        json!({ "command": "startDemo", "gameId": "legends-idle" }),
    );
    refused(&s, json!({ "command": "export", "profileId": demo }));
    let mut forged: Value = serde_json::from_str(text.as_str().unwrap()).unwrap();
    forged["accountKey"] = "demo-account".into();
    refused(
        &s,
        json!({ "command": "import", "text": forged.to_string() }),
    );
}

#[test]
fn typed_materials_are_validated_by_the_game() {
    let s = service();
    let demo = ask(
        &s,
        json!({ "command": "startDemo", "gameId": "legends-idle" }),
    );
    let save = |data: Value| json!({ "command": "saveManual", "profileId": demo, "section": "materials", "data": data });
    ask(&s, save(json!({ "essence": { "C": 12 } })));
    refused(&s, save(json!({ "essence": { "C": -1 } })));
    let coverage = ask(&s, json!({ "command": "coverage", "profileId": demo }));
    let field = coverage
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["field"] == "Essências e materiais")
        .unwrap();
    assert_eq!(
        (field["available"].as_bool(), field["source"].as_str()),
        (Some(true), Some("manual"))
    );
}

#[test]
fn history_limit_removes_only_old_hunts() {
    let s = service();
    let demo = ask(
        &s,
        json!({ "command": "startDemo", "gameId": "legends-idle" }),
    );
    let count = || {
        let view = ask(
            &s,
            json!({ "command": "view", "profileId": demo, "name": "hunts" }),
        );
        view["sessions"].as_array().unwrap().len()
    };
    assert_eq!(count(), 2);
    ask(
        &s,
        json!({ "command": "setPreference", "key": "sessionRetentionDays", "value": "0" }),
    );
    assert_eq!(count(), 2);
    ask(
        &s,
        json!({ "command": "setPreference", "key": "sessionRetentionDays", "value": "1" }),
    );
    assert_eq!(count(), 1);
}

#[tokio::test]
async fn picture_keys_cannot_leave_their_folder() {
    let service = service();
    let folder = std::env::temp_dir().join("idle-companion-no-pictures");
    for key in [
        "item/../../etc",
        "item/a/b",
        "../x",
        "item/",
        "secret/x",
        "item/a.png",
    ] {
        assert_eq!(
            service.picture(&folder, "legends-idle", key).await,
            None,
            "{key}"
        );
    }
    assert_eq!(
        service.picture(&folder, "cookie-idle", "item/a").await,
        None
    );
}
