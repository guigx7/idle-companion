use crate::Millis;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use ts_rs::TS;

/// A fact extracted from a public source, with its provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeEntity {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub url: String,
    /// Plain text used by the local search index.
    pub search_text: String,
    #[ts(type = "unknown")]
    pub data: Value,
}

/// `text` counts what was read; `math` counts what the calculators can actually use.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KindCoverage {
    pub found: u32,
    pub imported: u32,
    pub math: u32,
    pub missing_fields: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeCoverage {
    pub kinds: BTreeMap<String, KindCoverage>,
    pub errors: Vec<String>,
}

/// An immutable, versioned ruleset. A failed sync never replaces a valid one.
#[derive(Debug, Clone, Default)]
pub struct KnowledgeSet {
    pub version: String,
    pub collected_at: Millis,
    pub entities: Vec<KnowledgeEntity>,
}

impl KnowledgeSet {
    pub fn kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a KnowledgeEntity> {
        self.entities.iter().filter(move |e| e.kind == kind)
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }
}

pub struct SourcePage {
    pub url: String,
    pub body: String,
}

pub struct KnowledgeBuild {
    pub entities: Vec<KnowledgeEntity>,
    pub coverage: KnowledgeCoverage,
}

/// Describes where a game's public facts live and how to read them. Fetching is generic.
pub trait KnowledgeProvider: Send + Sync {
    /// Only this host is ever contacted.
    fn host(&self) -> &str;
    /// Sitemap used to discover pages; no hardcoded entity list.
    fn sitemap_url(&self) -> &str;
    fn wants(&self, path: &str) -> bool;
    /// Must fail when the source no longer matches the expected schema.
    fn build(&self, pages: &[SourcePage]) -> Result<KnowledgeBuild, crate::GameError>;
    /// Page address of a picture the source publishes for `kind/name`. Pictures are fetched on
    /// demand to the player's machine and never shipped with the app.
    fn picture_url(&self, _kind: &str, _name: &str) -> Option<String> {
        None
    }
}
