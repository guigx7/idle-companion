//! Player state: validation of untrusted sections and typed access for the advisors.

use crate::catalog::{Catalog, Stats, quality_index};
use crate::formulas;
use idle_core::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

pub const SCHEMA: u32 = 1;
const MAX_ITEMS: usize = 5_000;

impl From<&Item> for WornRef {
    fn from(item: &Item) -> Self {
        Self {
            id: item.id.clone(),
            item_id: item.item_id.clone(),
            quality: item.quality.clone(),
            refine: item.refine,
        }
    }
}

/// Gold, bag and roster slots: shared by every champion of the account.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Account {
    pub gold: Option<f64>,
    pub bag_used: Option<u32>,
    pub bag_size: Option<u32>,
    pub open_slots: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TeamMember {
    pub champion_id: String,
    pub slot: u32,
    pub level: u32,
    pub xp: f64,
    pub xp_to_level: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub zone_id: Option<String>,
    pub last_zone: Option<String>,
    pub hunting: bool,
    pub focused: bool,
    #[ts(type = "number")]
    pub dead_until: i64,
    #[ts(type = "number | null")]
    pub rest_until: Option<i64>,
    /// Reason reported by the game when a hunt ends. Passed through as is.
    #[serde(deserialize_with = "loose_text")]
    pub ended: Option<String>,
    pub bag_full: bool,
    pub tree_pending: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct WornRef {
    pub id: String,
    pub item_id: String,
    pub quality: String,
    pub refine: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct RosterEntry {
    pub id: String,
    pub level: u32,
    pub power: f64,
    pub worn: Vec<WornRef>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Item {
    /// Instance id: two copies of the same definition are never merged.
    pub id: String,
    pub item_id: String,
    pub name: String,
    pub tier: String,
    pub quality: String,
    pub refine: u8,
    pub stats: Stats,
    pub stats_observed: bool,
    pub sell_value: Option<f64>,
    pub band_born: Option<u32>,
    pub band_raised: Option<u32>,
    pub count: u32,
    pub locked: bool,
    pub bought: bool,
    pub refine_fails: u32,
    pub sockets: u32,
    /// `bag`, `bank` or `worn`.
    pub location: String,
    pub worn_by: Option<String>,
}

impl Item {
    pub fn is_gear(&self) -> bool {
        matches!(self.tier.as_str(), "basic" | "boots" | "epic" | "legendary")
    }

    pub fn is_boots(&self) -> bool {
        self.tier == "boots"
    }

    pub fn quality_index(&self) -> usize {
        quality_index(&self.quality).unwrap_or(0)
    }

    /// Band that sets the level requirement and strength.
    pub fn band(&self) -> Option<u32> {
        self.band_raised.max(self.band_born)
    }

    pub fn label(&self) -> String {
        let refine = if self.refine > 0 {
            format!(" +{}", self.refine)
        } else {
            String::new()
        };
        format!("{} {}{}", self.name, self.quality, refine)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TreeState {
    pub ranks: BTreeMap<String, u32>,
    pub budget: u32,
    pub spent: u32,
    pub feats: BTreeMap<String, f64>,
}

impl TreeState {
    pub fn free(&self) -> u32 {
        self.budget.saturating_sub(self.spent)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ChampionState {
    pub level: u32,
    pub power: Option<f64>,
    /// Attributes in champion units, items and talents included.
    pub stats: Option<Stats>,
    /// What was worn when the attributes were read. They stay useful after a swap only because
    /// the difference is known.
    pub worn: Option<Vec<WornRef>>,
    pub tree: Option<TreeState>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Mission {
    pub id: String,
    pub kind: String,
    pub metric: String,
    pub subject: Option<String>,
    pub target: f64,
    pub progress: f64,
    pub claimed: bool,
    #[ts(type = "number")]
    pub ends_at: i64,
}

/// Materials kept outside the bag slots.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Materials {
    /// Essence by quality, `C` to `SS`.
    pub essence: BTreeMap<String, u32>,
    /// Everything else, by the id the game uses.
    pub others: BTreeMap<String, u32>,
}

/// `C` to `SS` when a material id names an essence.
fn essence_letter(id: &str) -> Option<&'static str> {
    let id = id.to_ascii_lowercase();
    let mut parts = id.split(['-', '_', ':', '.']);
    if !parts.clone().any(|p| p.starts_with("essenc")) {
        return None;
    }
    parts.find_map(|p| {
        ["C", "B", "A", "S", "SS"]
            .into_iter()
            .find(|q| q.eq_ignore_ascii_case(p))
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Telemetry {
    /// `source|type` → damage.
    pub dealt: BTreeMap<String, f64>,
    pub taken: BTreeMap<String, f64>,
}

/// Only `null` was ever observed for some fields: accept any shape instead of losing the message.
fn loose_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Null | Value::Bool(false) => None,
        Value::String(text) => Some(text.chars().take(64).collect()),
        _ => Some("desconhecido".into()),
    })
}

fn de<T: DeserializeOwned>(value: &Value) -> Option<T> {
    serde_json::from_value(value.clone()).ok()
}

fn invalid(section: &str, why: impl std::fmt::Display) -> GameError {
    GameError::InvalidSnapshot(format!("seção '{section}': {why}"))
}

fn checked<T: DeserializeOwned>(name: &str, value: &Value) -> Result<T, GameError> {
    serde_json::from_value(value.clone()).map_err(|e| invalid(name, e))
}

fn finite_stats(value: &Value) -> Stats {
    value
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.clone(), v.as_f64()?)))
        .filter(|(_, v)| v.is_finite())
        .collect()
}

fn parse_item(raw: &Value, focused: Option<&str>) -> Option<Item> {
    let text = |key: &str| raw.get(key).and_then(Value::as_str);
    let uint = |key: &str| raw.get(key).and_then(Value::as_u64).map(|v| v as u32);
    let band = |key: &str| {
        raw.get("band")
            .and_then(|b| b.get(key))
            .and_then(Value::as_u64)
            .map(|v| v as u32)
    };
    let worn = raw.get("equipped").and_then(Value::as_bool) == Some(true);
    let quality = text("quality")?;
    quality_index(quality)?;
    Some(Item {
        id: text("id")?.to_owned(),
        item_id: text("itemId")?.to_owned(),
        name: text("name").unwrap_or(text("itemId")?).to_owned(),
        tier: text("tier")?.to_owned(),
        quality: quality.to_owned(),
        refine: uint("refine").unwrap_or(0).min(10) as u8,
        stats: finite_stats(raw.get("stats").unwrap_or(&Value::Null)),
        stats_observed: raw.get("stats").is_some(),
        sell_value: raw.get("sellValue").and_then(Value::as_f64),
        band_born: band("born"),
        band_raised: band("raised"),
        count: uint("count").unwrap_or(1),
        locked: raw.get("locked").and_then(Value::as_bool) == Some(true),
        bought: raw.get("bought").and_then(Value::as_bool) == Some(true),
        refine_fails: uint("refineFails").unwrap_or(0),
        sockets: raw
            .get("sockets")
            .and_then(Value::as_array)
            .map_or(0, |s| s.len() as u32),
        location: if worn { "worn" } else { "bag" }.to_owned(),
        worn_by: worn.then(|| focused.map(str::to_owned)).flatten(),
    })
}

struct Builder<'a> {
    raw: &'a RawSnapshot,
    sections: BTreeMap<String, Section>,
    sessions: Vec<ActivitySession>,
    warnings: Vec<String>,
}

impl Builder<'_> {
    fn put<T: Serialize>(&mut self, name: &str, data: &T, completeness: Completeness) {
        self.sections.insert(
            name.to_owned(),
            Section {
                observed_at: self.raw.captured_at,
                source: self.raw.source,
                completeness,
                data: serde_json::to_value(data).unwrap_or_default(),
            },
        );
    }

    fn character(&mut self, section: &str, character: &Value) -> Result<(), GameError> {
        let id = character
            .get("championId")
            .and_then(Value::as_str)
            .filter(|id| is_slug(id))
            .ok_or_else(|| invalid(section, "championId ausente"))?;
        let level = character
            .get("level")
            .and_then(Value::as_u64)
            .filter(|l| (1..=10_000).contains(l))
            .ok_or_else(|| invalid(section, "nível inválido"))? as u32;
        let mut account: Account = de(character).unwrap_or_default();
        account.open_slots = None;
        // Slots travel only with team updates and live in their own section.
        self.put("account", &account, Completeness::Complete);

        let tree = character.get("tree").and_then(de::<TreeState>);
        if tree.is_none() {
            self.warnings
                .push("árvore ausente ou em formato novo".into());
        }
        if let Some(stats) = character.get("stats").map(finite_stats) {
            let state = ChampionState {
                level,
                power: character.get("power").and_then(Value::as_f64),
                stats: Some(stats),
                worn: None, // filled by `sign_sheets`
                tree: tree.clone(),
            };
            self.put(&format!("champion:{id}"), &state, Completeness::Complete);
        }
        if let Some(tree) = tree {
            self.put(&format!("tree:{id}"), &tree, Completeness::Complete);
        }
        if let Some(raw_items) = character.get("inventory").and_then(Value::as_array) {
            if raw_items.len() > MAX_ITEMS {
                return Err(invalid(section, "itens demais"));
            }
            let mut seen = BTreeSet::new();
            let items: Vec<Item> = raw_items
                .iter()
                .filter_map(|raw| parse_item(raw, Some(id)))
                .filter(|item| seen.insert(item.id.clone()))
                .collect();
            let skipped = raw_items.len() - items.len();
            let completeness = if skipped == 0 {
                Completeness::Complete
            } else {
                self.warnings
                    .push(format!("{skipped} itens não reconhecidos ou repetidos"));
                Completeness::Partial
            };
            let worn: Vec<&Item> = items.iter().filter(|i| i.worn_by.is_some()).collect();
            self.put(&format!("worn:{id}"), &worn, completeness);
            self.put("inventory", &items, completeness);
        }
        Ok(())
    }

    /// Bank chest and materials, received by the page when the bag opens.
    fn vault(&mut self, vault: &Value) -> Result<(), GameError> {
        let raw_items = vault
            .get("items")
            .and_then(Value::as_array)
            .filter(|items| items.len() <= MAX_ITEMS)
            .ok_or_else(|| invalid("vault", "baú em formato novo"))?;
        let items: Vec<Item> = raw_items
            .iter()
            .filter_map(|raw| parse_item(raw, None))
            .collect();
        if items.len() < raw_items.len() {
            self.warnings.push("itens do baú não reconhecidos".into());
        }
        self.put("bank", &items, Completeness::Complete);
        let Some(raw) = vault.get("materials").and_then(Value::as_object) else {
            return Ok(());
        };
        let mut materials = Materials::default();
        for (id, count) in raw.iter().take(MAX_ITEMS) {
            let count = count.as_u64().and_then(|n| u32::try_from(n).ok());
            let (Some(count), true) = (count, id.len() <= 64) else {
                // A wrong stock would be worse than none.
                self.warnings.push("materiais em formato novo".into());
                return Ok(());
            };
            match essence_letter(id) {
                Some(letter) => *materials.essence.entry(letter.into()).or_default() += count,
                None if id.to_ascii_lowercase().contains("essenc") => {
                    self.warnings.push("essência em formato novo".into());
                    return Ok(());
                }
                None => {
                    materials.others.insert(id.clone(), count);
                }
            }
        }
        self.put("materials", &materials, Completeness::Complete);
        Ok(())
    }

    fn per_champion(&mut self, section: &str, value: &Value) -> Result<(), GameError> {
        let entries = value
            .as_object()
            .ok_or_else(|| invalid(section, "formato novo"))?;
        for (id, data) in entries.iter().filter(|(id, _)| is_slug(id)).take(64) {
            if section == "trees" {
                match de::<TreeState>(data) {
                    Some(tree) => self.put(&format!("tree:{id}"), &tree, Completeness::Complete),
                    None => self.warnings.push("árvore em formato novo".into()),
                }
            } else if let Some(raw) = data.get("worn").and_then(Value::as_array) {
                let worn: Vec<Item> = raw
                    .iter()
                    .take(32)
                    .filter_map(|item| parse_item(item, Some(id)))
                    .collect();
                self.put(&format!("worn:{id}"), &worn, Completeness::Complete);
            }
        }
        Ok(())
    }

    fn claim(&mut self, claim: &Value) -> Result<(), GameError> {
        if let Some(character) = claim.get("character").filter(|c| c.is_object()) {
            self.character("claim", character)?;
        }
        let team: Vec<TeamMember> = match claim.get("team") {
            Some(team) => checked("claim.team", team)?,
            None => vec![],
        };
        if !team.is_empty() {
            self.put("team", &team, Completeness::Complete);
        }
        if let Some(slots) = claim.get("openSlots").and_then(Value::as_u64) {
            self.put("slots", &slots, Completeness::Complete);
        }
        let Some(focused) = team.iter().find(|m| m.focused) else {
            return Ok(());
        };
        if let Some(telemetry) = claim.get("telemetry").and_then(de::<Telemetry>)
            && !telemetry.dealt.is_empty()
        {
            self.put(
                &format!("telemetry:{}", focused.champion_id),
                &telemetry,
                Completeness::Partial,
            );
        }
        let Some(idle) = claim.get("idle") else {
            return Ok(());
        };
        let int = |key: &str| idle.get(key).and_then(Value::as_i64);
        if let (Some(started_at), Some(last_at), Some(zone)) = (
            int("startedAt"),
            int("settledUntil"),
            idle.get("zoneId").and_then(Value::as_str),
        ) && last_at > started_at
            && is_slug(zone)
        {
            // Cumulative counters keyed by start time: a repeated report can never add up twice.
            let mut metrics = BTreeMap::new();
            for (key, metric) in [
                ("xpGained", "xp"),
                ("goldGained", "gold"),
                ("kills", "kills"),
            ] {
                if let Some(value) = idle.get(key).and_then(Value::as_f64) {
                    metrics.insert(metric.to_owned(), value.max(0.0));
                }
            }
            if let Some(potions) = claim.get("sessionPotions").and_then(Value::as_f64) {
                metrics.insert("potions".into(), potions.max(0.0));
            }
            self.sessions.push(ActivitySession {
                actor_id: focused.champion_id.clone(),
                place_id: zone.to_owned(),
                started_at,
                last_at,
                metrics,
                context: serde_json::json!({
                    "level": focused.level,
                    "power": claim.pointer("/character/power"),
                }),
                source: self.raw.source,
            });
        }
        Ok(())
    }
}

fn is_slug(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Notes on every attribute sheet what the champion wore at that moment. The bag is only sent when
/// it changes, so a sheet without one refers to the last list known.
pub fn sign_sheets(known: &BTreeMap<String, Section>, sections: &mut BTreeMap<String, Section>) {
    let worn: BTreeMap<String, Vec<WornRef>> = sections
        .keys()
        .filter_map(|name| name.strip_prefix("champion:"))
        .filter_map(|id| {
            let name = format!("worn:{id}");
            let list: Vec<Item> = de(&sections.get(&name).or(known.get(&name))?.data)?;
            Some((id.to_owned(), list.iter().map(WornRef::from).collect()))
        })
        .collect();
    for (id, list) in worn {
        if let Some(section) = sections.get_mut(&format!("champion:{id}"))
            && section.data.get("worn").is_none_or(Value::is_null)
        {
            section.data["worn"] = serde_json::to_value(list).unwrap_or_default();
        }
    }
}

/// Accepts connector sections (`me`, `champions`, `claim`, `missions`, `vault`, `gear`,
/// `trees`) and already normalised ones
/// (exports and manual entry). Unknown sections are reported, never stored.
pub fn normalize(raw: &RawSnapshot) -> Result<NormalizedSnapshot, GameError> {
    if raw.schema_version != SCHEMA {
        return Err(GameError::UnsupportedSchema {
            found: raw.schema_version,
            supported: SCHEMA,
        });
    }
    let mut b = Builder {
        raw,
        sections: BTreeMap::new(),
        sessions: vec![],
        warnings: vec![],
    };
    let full = Completeness::Complete;
    for (name, value) in &raw.sections {
        match name.as_str() {
            "me" => {
                let character = value
                    .get("character")
                    .ok_or_else(|| invalid(name, "personagem ausente"))?;
                b.character(name, character)?;
            }
            "claim" => b.claim(value)?,
            "vault" => b.vault(value)?,
            "gear" | "trees" => b.per_champion(name, value)?,
            "champions" => {
                let list = value.get("champions").unwrap_or(value);
                let roster: Vec<RosterEntry> = checked(name, list)?;
                b.put("roster", &roster, full);
            }
            "missions" => {
                let list = value.get("missions").unwrap_or(value);
                b.put(name, &checked::<Vec<Mission>>(name, list)?, full);
            }
            "account" => b.put(name, &checked::<Account>(name, value)?, full),
            "slots" => b.put(name, &checked::<u32>(name, value)?, full),
            "team" => b.put(name, &checked::<Vec<TeamMember>>(name, value)?, full),
            "roster" => b.put(name, &checked::<Vec<RosterEntry>>(name, value)?, full),
            "materials" => b.put(name, &checked::<Materials>(name, value)?, full),
            "inventory" | "bank" => {
                let mut items = checked::<Vec<Item>>(name, value)?;
                if items.len() > MAX_ITEMS
                    || items.iter().any(|i| quality_index(&i.quality).is_none())
                {
                    return Err(invalid(name, "itens inválidos"));
                }
                items.iter_mut().for_each(|i| i.refine = i.refine.min(10));
                b.put(name, &items, full);
            }
            _ => match name.split_once(':') {
                Some(("champion", id)) if is_slug(id) => {
                    b.put(name, &checked::<ChampionState>(name, value)?, full);
                }
                Some(("tree", id)) if is_slug(id) => {
                    b.put(name, &checked::<TreeState>(name, value)?, full);
                }
                Some(("worn", id)) if is_slug(id) => {
                    let mut items = checked::<Vec<Item>>(name, value)?;
                    items.truncate(32);
                    b.put(name, &items, full);
                }
                Some(("telemetry", id)) if is_slug(id) => {
                    b.put(name, &checked::<Telemetry>(name, value)?, full);
                }
                _ => b.warnings.push(format!("seção ignorada: {name}")),
            },
        }
    }
    if b.sections.is_empty() {
        return Err(invalid("*", "nenhuma seção reconhecida"));
    }
    if raw.source != DataSource::Live {
        // Live messages are signed by the tracker, which also knows the previous lists.
        sign_sheets(&BTreeMap::new(), &mut b.sections);
    }
    Ok(NormalizedSnapshot {
        game_id: raw.game_id.clone(),
        account_key: raw.account_key.clone(),
        display_name: raw.display_name.clone(),
        event_id: raw.event_id.clone(),
        captured_at: raw.captured_at,
        source: raw.source,
        sections: b.sections,
        sessions: b.sessions,
        warnings: b.warnings,
    })
}

/// Everything known about the account, each part with its own observation time.
#[derive(Debug, Clone, Default)]
pub struct Player {
    pub account: Account,
    pub team: Vec<TeamMember>,
    pub roster: BTreeMap<String, RosterEntry>,
    pub champions: BTreeMap<String, ChampionState>,
    pub telemetry: BTreeMap<String, Telemetry>,
    pub items: Vec<Item>,
    pub missions: Vec<Mission>,
    pub materials: Option<Materials>,
    pub seen: BTreeMap<String, Millis>,
    /// Champions whose gear changed after the last time it was read. Nothing about their slots may
    /// be claimed until the game shows them again.
    pub outdated: BTreeSet<String>,
}

impl Player {
    pub fn load(context: &AdvisorContext, catalog: &Catalog) -> Self {
        let section = |name: &str| context.sections.get(name);
        let mut player = Player {
            account: section("account")
                .and_then(|s| de(&s.data))
                .unwrap_or_default(),
            team: section("team")
                .and_then(|s| de(&s.data))
                .unwrap_or_default(),
            missions: section("missions")
                .and_then(|s| de(&s.data))
                .unwrap_or_default(),
            materials: section("materials").and_then(|s| de(&s.data)),
            seen: context
                .sections
                .iter()
                .map(|(k, s)| (k.clone(), s.observed_at))
                .collect(),
            ..Default::default()
        };
        player.account.open_slots = section("slots").and_then(|s| de(&s.data));
        let roster: Vec<RosterEntry> = section("roster")
            .and_then(|s| de(&s.data))
            .unwrap_or_default();
        player.roster = roster.into_iter().map(|r| (r.id.clone(), r)).collect();
        for (name, value) in &context.sections {
            match name.split_once(':') {
                Some(("champion", id)) => {
                    if let Some(state) = de(&value.data) {
                        player.champions.insert(id.to_owned(), state);
                    }
                }
                Some(("telemetry", id)) => {
                    if let Some(t) = de(&value.data) {
                        player.telemetry.insert(id.to_owned(), t);
                    }
                }
                _ => {}
            }
        }
        // The tree updates more often than the full sheet.
        for (name, value) in &context.sections {
            if let Some(("tree", id)) = name.split_once(':') {
                player.champions.entry(id.to_owned()).or_default().tree = de(&value.data);
            }
        }
        for member in &player.team {
            let state = player
                .champions
                .entry(member.champion_id.clone())
                .or_default();
            state.level = state.level.max(member.level);
        }
        let ids: Vec<String> = player.roster.keys().cloned().collect();
        for id in ids {
            // The page load and the open bag both list what a champion wears.
            let at = player.seen_at(&["roster"]);
            let seen = player.seen.entry(format!("worn:{id}")).or_default();
            *seen = at.max(*seen);
        }
        (player.items, player.outdated) = merge_items(context, catalog, &player.roster);
        player
    }

    /// Whether the list of worn items is complete and current.
    pub fn knows_gear(&self, champion: &str) -> bool {
        self.seen.contains_key(&format!("worn:{champion}")) && !self.outdated.contains(champion)
    }

    /// The instance as it was when worn, even if it was refined, sold or moved since.
    pub fn as_worn(&self, worn: &WornRef, catalog: &Catalog) -> Item {
        let now = self.items.iter().find(|i| i.id == worn.id);
        match now {
            Some(item) if item.refine == worn.refine => item.clone(),
            _ => {
                let mut item = derive_item(worn, "", catalog);
                item.band_born = now.and_then(|i| i.band_born);
                item.band_raised = now.and_then(|i| i.band_raised);
                item
            }
        }
    }

    pub fn is_active(&self, champion: &str) -> bool {
        self.team.iter().any(|m| m.champion_id == champion)
    }

    pub fn level(&self, champion: &str) -> u32 {
        let team = self
            .team
            .iter()
            .find(|m| m.champion_id == champion)
            .map(|m| m.level);
        let roster = self.roster.get(champion).map(|r| r.level);
        let sheet = self.champions.get(champion).map(|c| c.level);
        team.max(roster).max(sheet).unwrap_or(0)
    }

    pub fn worn(&self, champion: &str) -> impl Iterator<Item = &Item> {
        self.items
            .iter()
            .filter(move |i| i.worn_by.as_deref() == Some(champion))
    }

    /// Champions worth advising: the active team plus the ones the player marked.
    pub fn advised(&self, goals: &Goals) -> Vec<String> {
        let mut out = goals.priority_actors.clone();
        out.retain(|id| self.level(id) > 0);
        for member in &self.team {
            if !out.contains(&member.champion_id) {
                out.push(member.champion_id.clone());
            }
        }
        out
    }

    pub fn seen_at(&self, sections: &[&str]) -> Millis {
        sections
            .iter()
            .filter_map(|s| self.seen.get(*s))
            .copied()
            .min()
            .unwrap_or_default()
    }

    pub fn potions(&self) -> u32 {
        self.items
            .iter()
            .filter(|i| i.item_id.ends_with("health-potion"))
            .map(|i| i.count)
            .sum()
    }
}

/// One complete statement the game made about where items are.
enum Seen<'a> {
    Bank(Vec<Item>),
    Roster(&'a BTreeMap<String, RosterEntry>),
    Worn(&'a str, Vec<Item>),
    /// The shared bag, plus what the focused champion wears.
    Bag(Vec<Item>),
}

#[derive(Default)]
struct Ledger {
    items: BTreeMap<String, Item>,
    outdated: BTreeSet<String>,
}

impl Ledger {
    /// Records where an item is now. If it was on another champion, that champion's list is old:
    /// something took its place and only the game knows what.
    fn place(&mut self, item: Item) {
        let before = self
            .items
            .get(&item.id)
            .and_then(|old| old.worn_by.clone())
            .filter(|owner| item.worn_by.as_ref() != Some(owner));
        self.outdated.extend(before);
        self.items.insert(item.id.clone(), item);
    }

    /// Starts a new complete list for a champion.
    fn undress(&mut self, champion: &str) {
        for item in self.items.values_mut() {
            if item.worn_by.as_deref() == Some(champion) {
                item.worn_by = None;
                item.location = "bag".into();
            }
        }
    }

    fn apply(&mut self, seen: Seen, catalog: &Catalog) {
        match seen {
            Seen::Bank(list) => {
                self.items.retain(|_, i| i.location != "bank");
                for mut item in list {
                    item.location = "bank".into();
                    item.worn_by = None;
                    self.place(item);
                }
            }
            Seen::Bag(list) => {
                self.items.retain(|_, i| i.location != "bag");
                for item in list {
                    self.place(item);
                }
            }
            Seen::Worn(champion, list) => {
                self.undress(champion);
                for item in list {
                    self.place(item);
                }
                self.outdated.remove(champion);
            }
            Seen::Roster(roster) => {
                for id in roster.keys() {
                    self.undress(id);
                }
                for (id, worn) in roster
                    .iter()
                    .flat_map(|(id, r)| r.worn.iter().map(move |w| (id, w)))
                {
                    let known = self.items.get(&worn.id);
                    let mut item = match known {
                        Some(item) if item.refine == worn.refine => item.clone(),
                        _ => {
                            let mut item = derive_item(worn, id, catalog);
                            item.band_born = known.and_then(|i| i.band_born);
                            item.band_raised = known.and_then(|i| i.band_raised);
                            item
                        }
                    };
                    item.location = "worn".into();
                    item.worn_by = Some(id.clone());
                    self.place(item);
                }
                self.outdated.retain(|id| !roster.contains_key(id));
            }
        }
    }
}

/// Replays what the game said, oldest first, into one table of instances. Each statement replaces
/// only what it covers, so an item is always where it was seen last.
fn merge_items(
    context: &AdvisorContext,
    catalog: &Catalog,
    roster: &BTreeMap<String, RosterEntry>,
) -> (Vec<Item>, BTreeSet<String>) {
    let mut history: Vec<(Millis, u8, Seen)> = vec![];
    for (name, section) in &context.sections {
        let list = || de::<Vec<Item>>(&section.data).unwrap_or_default();
        // Within one message the most detailed source goes last.
        let (rank, seen) = match (name.as_str(), name.split_once(':')) {
            ("bank", _) => (0, Seen::Bank(list())),
            ("roster", _) => (1, Seen::Roster(roster)),
            ("inventory", _) => (3, Seen::Bag(list())),
            (_, Some(("worn", id))) => (2, Seen::Worn(id, list())),
            _ => continue,
        };
        history.push((section.observed_at, rank, seen));
    }
    history.sort_by_key(|(at, rank, _)| (*at, *rank));
    let mut ledger = Ledger::default();
    for (_, _, seen) in history {
        ledger.apply(seen, catalog);
    }
    (ledger.items.into_values().collect(), ledger.outdated)
}

/// Items worn by champions out of focus arrive without attributes: compute them from the ruleset.
fn derive_item(worn: &WornRef, owner: &str, catalog: &Catalog) -> Item {
    let definition = catalog.items.get(&worn.item_id);
    let quality = quality_index(&worn.quality).unwrap_or(0);
    let stats = match (definition, &catalog.rules) {
        (Some(def), Some(rules)) => def
            .stats
            .iter()
            .map(|(k, base)| {
                (
                    k.clone(),
                    formulas::item_stat(rules, k, *base, quality, worn.refine),
                )
            })
            .collect(),
        _ => Stats::new(),
    };
    Item {
        id: worn.id.clone(),
        item_id: worn.item_id.clone(),
        name: definition.map_or(worn.item_id.clone(), |d| d.name.clone()),
        tier: definition.map_or("unknown".into(), |d| d.tier.clone()),
        quality: worn.quality.clone(),
        refine: worn.refine.min(10),
        stats,
        stats_observed: false,
        count: 1,
        location: "worn".into(),
        worn_by: Some(owner.to_owned()),
        ..Default::default()
    }
}
