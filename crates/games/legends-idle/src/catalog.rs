//! Typed view of the versioned ruleset produced by the wiki sync.

use idle_core::{KnowledgeEntity, KnowledgeSet};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::{BTreeMap, HashMap};
use ts_rs::TS;

pub type Stats = BTreeMap<String, f64>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Ability {
    pub slot: String,
    /// Seconds per rank. Empty when the wiki lists none.
    pub cooldown: Vec<f64>,
    pub damage: Vec<DamagePart>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DamagePart {
    /// `physical`, `magic` or `true`.
    pub kind: String,
    pub flat: Vec<f64>,
    pub ad: Vec<f64>,
    pub bonus_ad: Vec<f64>,
    pub ap: Vec<f64>,
    /// Terms the calculator does not model (target health, bonus resistances...).
    pub unmodelled: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Champion {
    pub id: String,
    pub name: String,
    pub role: String,
    pub families: Vec<String>,
    /// Attribute → `(level, value)` in champion units (screen scale removed).
    pub growth: BTreeMap<String, Vec<(u32, f64)>>,
    pub abilities: Vec<Ability>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Feat {
    pub text: String,
    /// Counter name in the player's `feats`, when the wording is understood.
    pub metric: Option<String>,
    pub target: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum NodeKind {
    #[default]
    Talent,
    Technique,
    Stance,
    Apex,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TalentNode {
    pub id: String,
    pub name: String,
    pub skill: String,
    /// `None` for the root.
    pub path: Option<usize>,
    pub row: u32,
    pub kind: NodeKind,
    /// Points already spent in lower rows of the same path.
    pub gate: u32,
    /// Cost of each rank.
    pub costs: Vec<u32>,
    pub effects: Vec<String>,
    pub feat: Option<Feat>,
    pub synergies: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TalentPath {
    pub name: String,
    pub summary: String,
    /// Item ids of the set the wiki says matches this path.
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TalentCombo {
    pub name: String,
    pub nodes: Vec<String>,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Tree {
    pub champion: String,
    pub paths: Vec<TalentPath>,
    pub nodes: Vec<TalentNode>,
    pub combos: Vec<TalentCombo>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ItemDefinition {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub tier: String,
    pub family: Option<String>,
    pub first_band: u32,
    /// Quality A, no refine, in champion units.
    pub stats: Stats,
    /// Attributes listed by the wiki but unknown to the calculator.
    pub other_stats: Vec<String>,
    /// Names of passives/actives. They are shown but never quantified.
    pub special: Vec<String>,
    pub zones: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ZoneMonster {
    pub name: String,
    pub elite: bool,
    pub boss: bool,
    /// Start and end of the zone's level range, in screen units.
    pub health: (f64, f64),
    pub damage: (f64, f64),
    pub armor: f64,
    pub magic_resistance: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ZoneYield {
    pub xp: (f64, f64),
    pub gold: (f64, f64),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Zone {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub kind: String,
    pub levels: (u32, u32),
    pub opens_at: u32,
    pub monsters: Vec<ZoneMonster>,
    /// Kills per equipment drop, best and worst inside the range.
    pub kills_per_item: Option<(f64, f64)>,
    /// Champion id → average yield of a common kill at both ends of the range.
    pub yields: BTreeMap<String, ZoneYield>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClassFactors {
    pub ability: f64,
    pub attack: f64,
    pub item: f64,
}

/// Every table is indexed by quality, D to SSS.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CraftRules {
    pub quality: Vec<f64>,
    /// `[target level - 1][quality]`
    pub refine_chance: Vec<Vec<f64>>,
    pub refine_gold: Vec<f64>,
    /// Consecutive failures after which the next attempt is certain. Targets +1 to +7.
    pub refine_pity: Vec<Vec<u32>>,
    pub refine_gain: Vec<f64>,
    pub merge_chance: Vec<f64>,
    /// `(band, cost for S, SS, SSS)`
    pub raise_gold: Vec<(u32, Vec<f64>)>,
    pub class_factors: BTreeMap<String, ClassFactors>,
}

impl CraftRules {
    /// Structural sanity: a changed page must fail the sync instead of producing wrong costs.
    pub fn validate(&self) -> Result<(), String> {
        let table = |name: &str, rows: usize, len: usize, ok: bool| {
            if rows == len && ok {
                Ok(())
            } else {
                Err(format!("tabela inesperada: {name}"))
            }
        };
        table(
            "qualidade",
            self.quality.len(),
            7,
            self.quality.is_sorted() && (self.quality.get(3) == Some(&1.0)),
        )?;
        table(
            "chance de refino",
            self.refine_chance.len(),
            10,
            self.refine_chance
                .iter()
                .all(|r| r.len() == 7 && r.iter().all(|p| *p > 0.0 && *p <= 1.0)),
        )?;
        table("ouro do refino", self.refine_gold.len(), 7, true)?;
        table(
            "tentativa certa",
            self.refine_pity.len(),
            7,
            self.refine_pity.iter().all(|r| r.len() == 7),
        )?;
        table(
            "ganho do refino",
            self.refine_gain.len(),
            10,
            self.refine_gain.is_sorted(),
        )?;
        table("juntar", self.merge_chance.len(), 6, true)
    }
}

pub const QUALITIES: [&str; 7] = ["D", "C", "B", "A", "S", "SS", "SSS"];

pub fn quality_index(quality: &str) -> Option<usize> {
    QUALITIES.iter().position(|q| *q == quality)
}

#[derive(Debug, Default)]
pub struct Catalog {
    pub version: String,
    pub champions: HashMap<String, Champion>,
    pub trees: HashMap<String, Tree>,
    pub items: HashMap<String, ItemDefinition>,
    pub zones: Vec<Zone>,
    pub rules: Option<CraftRules>,
}

fn typed<T: DeserializeOwned>(entity: &KnowledgeEntity) -> Option<T> {
    serde_json::from_value(entity.data.clone()).ok()
}

impl Catalog {
    pub fn load(set: &KnowledgeSet) -> Self {
        let mut catalog = Catalog {
            version: set.version.clone(),
            ..Default::default()
        };
        for entity in &set.entities {
            let id = entity.id.clone();
            match entity.kind.as_str() {
                "champion" => {
                    typed(entity).map(|c| catalog.champions.insert(id, c));
                }
                "tree" => {
                    typed(entity).map(|t| catalog.trees.insert(id, t));
                }
                "item" => {
                    typed(entity).map(|i| catalog.items.insert(id, i));
                }
                "zone" => catalog.zones.extend(typed::<Zone>(entity)),
                "rules" => catalog.rules = typed(entity),
                _ => {}
            }
        }
        catalog.zones.sort_by_key(|z| z.levels);
        catalog
    }

    pub fn zone(&self, id: &str) -> Option<&Zone> {
        self.zones.iter().find(|z| z.id == id)
    }

    /// Picture key of the skill a talent belongs to.
    pub fn skill_picture(&self, champion: &str, node: &str) -> String {
        let skill = self
            .trees
            .get(champion)
            .and_then(|t| t.nodes.iter().find(|n| n.id == node))
            .map_or("Passiva", |n| n.skill.as_str());
        let slot = if skill.len() == 1 { skill } else { "p" };
        format!("skill/{champion}-{}", slot.to_ascii_lowercase())
    }

    pub fn champion_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.champions.get(id).map_or(id, |c| c.name.as_str())
    }

    pub fn zone_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.zone(id).map_or(id, |z| z.name.as_str())
    }
}
