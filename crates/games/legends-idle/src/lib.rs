//! Legends Idle module: rules, knowledge source, normaliser and advisors.
//! Nothing outside this crate may depend on Legends Idle concepts.

mod advice;
mod catalog;
mod formulas;
mod gear;
mod hunt;
mod inventory;
mod model;
mod ornn;
mod outlook;
mod pace;
mod state;
mod talents;
#[cfg(test)]
mod tests;
mod views;
mod wiki;

use catalog::Catalog;
use idle_core::*;
use serde::Serialize;
use serde_json::Value;
use state::Player;
use std::sync::{Arc, Mutex};
use ts_rs::TS;

pub const GAME_ID: &str = "legends-idle";
/// Version of the calculators, independent from the wiki version.
pub const RULESET: &str = "li-1";
pub(crate) const OBJECTIVES: [(&str, &str); 6] = [
    ("balanced", "Balanceado"),
    ("xp", "XP e progressão"),
    ("gold", "Ouro"),
    ("loot", "Itens"),
    ("boss", "Chefes"),
    ("afk", "Sobreviver AFK"),
];

#[derive(Default)]
pub struct LegendsIdle {
    /// Parsing the ruleset is the slow part of a request; it only changes with its version.
    catalog: Mutex<Option<Arc<Catalog>>>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
struct InventoryView {
    names: views::Names,
    items: Vec<inventory::SortedItem>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
struct OrnnView {
    names: views::Names,
    plan: ornn::CraftPlan,
}

impl LegendsIdle {
    fn catalog(&self, set: &KnowledgeSet) -> Arc<Catalog> {
        let mut slot = self.catalog.lock().unwrap_or_else(|e| e.into_inner());
        match slot.as_ref() {
            Some(cached) if cached.version == set.version => cached.clone(),
            _ => {
                let fresh = Arc::new(Catalog::load(set));
                *slot = Some(fresh.clone());
                fresh
            }
        }
    }
}

struct Analysis {
    champions: Vec<String>,
    gear: Vec<gear::GearPlan>,
    craft: ornn::CraftPlan,
    inventory: Vec<inventory::SortedItem>,
}

fn analyse(context: &AdvisorContext, catalog: &Catalog, player: &Player) -> Analysis {
    let champions = player.advised(&context.goals);
    let gear = gear::plan(catalog, player, &context.goals, &champions, None);
    let reserved = inventory::reserved(&gear);
    let craft = ornn::plan(catalog, player, &context.goals, &gear, &reserved);
    let inventory = inventory::sort(catalog, player, &gear, &craft);
    Analysis {
        champions,
        gear,
        craft,
        inventory,
    }
}

fn json<T: Serialize>(value: &T) -> Result<Value, GameError> {
    serde_json::to_value(value).map_err(|e| GameError::Unsupported(e.to_string()))
}

fn parameters<T: serde::de::DeserializeOwned>(params: &Value) -> Result<T, GameError> {
    serde_json::from_value(params.clone()).map_err(|e| GameError::Unsupported(e.to_string()))
}

impl GamePlugin for LegendsIdle {
    fn descriptor(&self) -> GameDescriptor {
        GameDescriptor {
            id: GAME_ID.into(),
            name: "Legends Idle".into(),
            website: "https://legendsidle.lol/jogar".into(),
            knowledge_url: Some(wiki::BASE.into()),
            snapshot_schema: state::SCHEMA,
            ruleset: RULESET.into(),
            objectives: OBJECTIVES
                .iter()
                .map(|(id, label)| ((*id).into(), (*label).into()))
                .collect(),
        }
    }

    fn capabilities(&self) -> GameCapabilities {
        use Capability::*;
        [
            Roster,
            Inventory,
            Gear,
            Talents,
            Crafting,
            Combat,
            ActivityTracking,
            Resources,
            Quests,
            Wiki,
            LiveSync,
            Import,
        ]
        .into()
    }

    fn validate_snapshot(&self, snapshot: &RawSnapshot) -> Result<NormalizedSnapshot, GameError> {
        state::normalize(snapshot)
    }

    fn track(
        &self,
        known: &std::collections::BTreeMap<String, Section>,
        recent: &[ActivitySession],
        snapshot: &mut NormalizedSnapshot,
    ) {
        state::sign_sheets(known, &mut snapshot.sections);
        pace::track(known, recent, snapshot);
    }

    fn recommend(&self, context: &AdvisorContext) -> Result<Vec<Recommendation>, GameError> {
        let catalog = self.catalog(&context.knowledge);
        let player = Player::load(context, &catalog);
        let analysis = analyse(context, &catalog, &player);
        let talents: Vec<_> = analysis
            .champions
            .iter()
            .filter_map(|id| talents::plan(&catalog, &player, &context.goals, id, 0, None))
            .collect();
        let hunts: Vec<_> = analysis
            .champions
            .iter()
            .map(|id| hunt::plan(context, &catalog, &player, id))
            .collect();
        Ok(advice::Advice {
            context,
            catalog: &catalog,
            player: &player,
            gear: &analysis.gear,
            talents: &talents,
            craft: &analysis.craft,
            hunts: &hunts,
            inventory: &analysis.inventory,
        }
        .all())
    }

    fn view(
        &self,
        name: &str,
        context: &AdvisorContext,
        params: &Value,
    ) -> Result<Value, GameError> {
        let catalog = self.catalog(&context.knowledge);
        let player = Player::load(context, &catalog);
        let names = || views::Names::of(&catalog);
        match name {
            "overview" => {
                let hunts: Vec<_> = player
                    .team
                    .iter()
                    .map(|m| hunt::plan(context, &catalog, &player, &m.champion_id))
                    .collect();
                json(&views::overview(context, &catalog, &player, &hunts))
            }
            "inventory" => json(&InventoryView {
                names: names(),
                items: analyse(context, &catalog, &player).inventory,
            }),
            "ornn" => json(&OrnnView {
                names: names(),
                plan: analyse(context, &catalog, &player).craft,
            }),
            "hunts" => {
                let mut plans: Vec<_> = player
                    .advised(&context.goals)
                    .iter()
                    .map(|id| hunt::plan(context, &catalog, &player, id))
                    .collect();
                views::trim_zones(&mut plans);
                json(&views::HuntView {
                    names: names(),
                    plans,
                    sessions: pace::without_overlap(&context.sessions)
                        .take(200)
                        .map(views::session_view)
                        .collect(),
                })
            }
            "build" => {
                let p: views::BuildParams = parameters(params)?;
                // Include the whole team so the screen shows the same global allocation as the
                // dashboard, unless the player is exploring another objective.
                let mut champions = player.advised(&context.goals);
                if !champions.contains(&p.champion_id) {
                    champions.push(p.champion_id.clone());
                }
                let gear = gear::plan(
                    &catalog,
                    &player,
                    &context.goals,
                    &champions,
                    p.objective.as_deref(),
                )
                .into_iter()
                .find(|g| g.champion_id == p.champion_id);
                let mut goals = context.goals.clone();
                if let Some(objective) = &p.objective {
                    goals
                        .actor_objectives
                        .insert(p.champion_id.clone(), objective.clone());
                }
                let talents = talents::plan(
                    &catalog,
                    &player,
                    &goals,
                    &p.champion_id,
                    p.horizon.min(50),
                    p.path,
                );
                let wanted = talents
                    .as_ref()
                    .map(|t| t.path_items.clone())
                    .unwrap_or_default();
                json(&views::BuildView {
                    names: names(),
                    target: views::target_items(&catalog, &player, &p.champion_id, &wanted),
                    tree: catalog.trees.get(&p.champion_id).cloned(),
                    gear,
                    talents,
                })
            }
            "simulate" => {
                let p: views::SimulationParams = parameters(params)?;
                json(&talents::simulate(
                    &catalog,
                    &player,
                    &p.champion_id,
                    &p.history,
                ))
            }
            "compare" => {
                let p: views::CompareParams = parameters(params)?;
                json(&views::compare(&catalog, &player, &p))
            }
            other => Err(GameError::Unsupported(other.to_owned())),
        }
    }

    fn coverage(&self, context: &AdvisorContext) -> Vec<FieldCoverage> {
        let any = |prefix: &str| {
            context
                .sections
                .iter()
                .filter(|(k, _)| k.split(':').next() == Some(prefix))
                .max_by_key(|(_, s)| s.observed_at)
                .map(|(_, s)| s)
        };
        let field =
            |group: &str, field: &str, section: Option<&Section>, hint: &str| FieldCoverage {
                group: group.into(),
                field: field.into(),
                available: section.is_some(),
                observed_at: section.map(|s| s.observed_at),
                source: section.map(|s| s.source),
                hint: hint.into(),
            };
        let sessions = context.sessions.first();
        vec![
            field(
                "Conta",
                "Ouro e mochila",
                any("account"),
                "Abra o jogo com a extensão ativa.",
            ),
            field(
                "Conta",
                "Vagas do time",
                any("slots"),
                "Aparece quando há uma caçada na tela.",
            ),
            field(
                "Time",
                "Campeões ativos, nível, vida e zona",
                any("team"),
                "Aparece quando há uma caçada na tela.",
            ),
            field(
                "Time",
                "Elenco e itens equipados de todos",
                any("roster"),
                "Recarregue a página do jogo.",
            ),
            field(
                "Campeão",
                "Atributos completos",
                any("champion"),
                "O jogo só mostra os do campeão em foco. Cada um é lido quando você passa por ele.",
            ),
            field(
                "Talentos",
                "Pontos, talentos e façanhas",
                any("tree"),
                "Os do time inteiro chegam quando você abre a mochila (tecla I).",
            ),
            field(
                "Inventário",
                "Mochila, com cada item separado",
                any("inventory"),
                "Recarregue a página do jogo.",
            ),
            field(
                "Inventário",
                "Baú do banco",
                any("bank"),
                "Abra a mochila no jogo (tecla I): o baú vem junto.",
            ),
            field(
                "Ornn",
                "Essências e materiais",
                any("materials"),
                "Abra a mochila no jogo (tecla I).",
            ),
            FieldCoverage {
                group: "Caçada".into(),
                field: "Sessões, XP, ouro e abates".into(),
                available: sessions.is_some(),
                observed_at: sessions.map(|s| s.last_at),
                source: sessions.map(|s| s.source),
                hint: "Medidas só do campeão em foco, com a aba aberta.".into(),
            },
            field(
                "Objetivos",
                "Missões",
                any("missions"),
                "Recarregue a página do jogo.",
            ),
        ]
    }

    fn knowledge_provider(&self) -> Option<&dyn KnowledgeProvider> {
        Some(&wiki::WikiProvider)
    }

    fn demo_snapshots(&self, now: Millis) -> Vec<RawSnapshot> {
        let Ok(mut snapshots) = serde_json::from_str::<Vec<RawSnapshot>>(include_str!(
            "../../../../fixtures/legends-idle/demo-account.json"
        )) else {
            return vec![];
        };
        // The fixture is stored with times relative to zero.
        for snapshot in &mut snapshots {
            snapshot.captured_at += now;
            if let Some(idle) = snapshot
                .sections
                .get_mut("claim")
                .and_then(|c| c.get_mut("idle"))
            {
                for key in ["startedAt", "settledUntil"] {
                    if let Some(at) = idle.get(key).and_then(Value::as_i64) {
                        idle[key] = (at + now).into();
                    }
                }
            }
            if let Some(list) = snapshot
                .sections
                .get_mut("missions")
                .and_then(|m| m.get_mut("missions"))
                .and_then(Value::as_array_mut)
            {
                for mission in list {
                    if let Some(at) = mission.get("endsAt").and_then(Value::as_i64) {
                        mission["endsAt"] = (at + now).into();
                    }
                }
            }
        }
        snapshots
    }
}
