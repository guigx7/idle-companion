//! Talent Advisor: a legal purchase sequence over the real requirement graph.

use crate::catalog::*;
use crate::formulas::{level_for_points, talent_points};
use crate::model::*;
use crate::state::{Player, TreeState};
use crate::wiki::number;
use idle_core::Goals;
use serde::Serialize;
use std::collections::BTreeMap;
use ts_rs::TS;

const BEAM: usize = 24;

// Structural weights, used only to order purchases whose benefit cannot be computed. They are
// product heuristics and are reported to the player as such.
const MAIN_PATH_POINT: f64 = 0.0015;
const OTHER_PATH_POINT: f64 = 0.0003;
const KEY_NODE: f64 = 0.03;
const OWNED_SET_ITEM: f64 = 0.02;

type Ranks = BTreeMap<String, u32>;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "type")]
#[ts(export)]
pub enum Blocker {
    MaxRank,
    Gate {
        need: u32,
        have: u32,
    },
    Exclusive {
        chosen: String,
    },
    Feat {
        text: String,
        target: f64,
        progress: Option<f64>,
    },
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TalentStep {
    pub node_id: String,
    pub name: String,
    pub path: Option<String>,
    pub from_rank: u32,
    pub to_rank: u32,
    pub cost: u32,
    /// Points spent in the tree after this step.
    pub total_after: u32,
    /// Level at which the points exist.
    pub at_level: u32,
    pub affordable_now: bool,
    /// Estimated gain, when at least part of the talent can be computed.
    pub gain: Option<f64>,
    pub effects: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BlockedNode {
    pub node_id: String,
    pub name: String,
    pub blocker: Blocker,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TalentPlan {
    pub champion_id: String,
    pub free: u32,
    pub spent: u32,
    pub budget: u32,
    pub path: String,
    pub path_summary: String,
    pub path_items: Vec<String>,
    pub ranks: BTreeMap<String, u32>,
    pub steps: Vec<TalentStep>,
    pub blocked: Vec<BlockedNode>,
}

fn rank(ranks: &Ranks, id: &str) -> u32 {
    ranks.get(id).copied().unwrap_or(0)
}

fn paid(node: &TalentNode, ranks: &Ranks) -> u32 {
    node.costs.iter().take(rank(ranks, &node.id) as usize).sum()
}

/// Points spent in rows below `row` of the same path.
fn below(tree: &Tree, ranks: &Ranks, path: usize, row: u32) -> u32 {
    tree.nodes
        .iter()
        .filter(|n| n.path == Some(path) && n.row < row)
        .map(|n| paid(n, ranks))
        .sum()
}

pub fn path_points(tree: &Tree, ranks: &Ranks, path: usize) -> u32 {
    below(tree, ranks, path, u32::MAX)
}

/// `Ok(cost)` when the next rank of the node can legally be bought.
pub fn next_cost(
    tree: &Tree,
    ranks: &Ranks,
    feats: &BTreeMap<String, f64>,
    node: &TalentNode,
) -> Result<u32, Blocker> {
    let current = rank(ranks, &node.id);
    let cost = *node.costs.get(current as usize).ok_or(Blocker::MaxRank)?;
    if let Some(path) = node.path {
        let have = below(tree, ranks, path, node.row);
        if have < node.gate {
            return Err(Blocker::Gate {
                need: node.gate,
                have,
            });
        }
        if matches!(node.kind, NodeKind::Stance | NodeKind::Apex)
            && let Some(other) = tree.nodes.iter().find(|n| {
                n.path == node.path
                    && n.row == node.row
                    && n.id != node.id
                    && rank(ranks, &n.id) > 0
            })
        {
            return Err(Blocker::Exclusive {
                chosen: other.name.clone(),
            });
        }
    }
    // The feat is only required for the first purchase.
    if current == 0
        && let Some(feat) = &node.feat
    {
        let progress = feat.metric.as_ref().and_then(|m| feats.get(m)).copied();
        if progress.is_none_or(|p| p < feat.target) {
            return Err(Blocker::Feat {
                text: feat.text.clone(),
                target: feat.target,
                progress,
            });
        }
    }
    Ok(cost)
}

/// Applies one unconditional effect sentence, scaled by the share of the talent already paid.
/// Conditional sentences return `false` and are shown as text only.
fn apply_effect(
    sentence: &str,
    share: f64,
    stats: &mut Stats,
    mods: &mut Modifiers,
    base_as: f64,
) -> bool {
    let sentence = sentence.trim().trim_end_matches('.');
    if sentence.contains([':', ','])
        && !sentence.rsplit(' ').next().is_some_and(|v| v.contains(','))
    {
        return false;
    }
    let Some((label, raw)) = sentence.rsplit_once(' ') else {
        return false;
    };
    let percent = raw.ends_with('%');
    let Some(value) = number(raw).filter(|_| raw.starts_with(['+', '−', '-'])) else {
        return false;
    };
    let value = share * if percent { value / 100.0 } else { value };
    let slot = |text: &str| -> Option<String> {
        matches!(text, "Q" | "W" | "E" | "R").then(|| text.to_lowercase())
    };
    let mut multiply = |key: &str| {
        if let Some(v) = stats.get_mut(key) {
            *v *= 1.0 + value;
        }
    };
    let boost = |mods: &mut Modifiers, key: &str| {
        *mods.damage.entry(key.to_owned()).or_insert(1.0) *= 1.0 + value;
    };
    match (label, percent) {
        ("Dano de ataque", true) => multiply("ad"),
        ("Poder de habilidade", true) => multiply("ap"),
        ("Vida máxima", true) => multiply("hp"),
        ("Armadura", true) => multiply("armor"),
        ("Resistência mágica", true) => multiply("mr"),
        ("Velocidade de ataque", true) => {
            *stats.entry("attackSpeed".into()).or_default() += value * base_as;
        }
        ("Chance de crítico", true) => *stats.entry("critChance".into()).or_default() += value,
        ("Dano crítico", true) => *stats.entry("critDamage".into()).or_default() += value,
        ("Penetração de armadura", true) => {
            *stats.entry("armorPenPct".into()).or_default() += value;
        }
        ("Penetração mágica", true) => *stats.entry("magicPenPct".into()).or_default() += value,
        ("Aceleração de habilidade", false) => {
            *stats.entry("abilityHaste".into()).or_default() += value;
        }
        ("Dano recebido", true) => {
            let taken = if mods.damage_taken > 0.0 {
                mods.damage_taken
            } else {
                1.0
            };
            mods.damage_taken = taken * (1.0 + value);
        }
        ("Dano com ataques básicos", true) => boost(mods, "attack"),
        ("Dano com efeitos de itens", true) => boost(mods, "item"),
        ("Todo dano", true) => ["attack", "q", "w", "e", "r", "item"]
            .iter()
            .for_each(|k| boost(mods, k)),
        ("Dano com habilidades", true) => {
            ["q", "w", "e", "r"].iter().for_each(|k| boost(mods, k));
        }
        ("Recarga das habilidades", true) => {
            for k in ["q", "w", "e", "r"] {
                *mods.cooldown.entry(k.into()).or_insert(1.0) *= 1.0 + value;
            }
        }
        _ => {
            if let Some(s) = label.strip_prefix("Dano com ").and_then(slot) {
                boost(mods, &s);
            } else if let Some(s) = label.strip_prefix("Recarga de ").and_then(slot) {
                *mods.cooldown.entry(s).or_insert(1.0) *= 1.0 + value;
            } else if let Some(s) = label.strip_prefix("Aceleração de ").and_then(slot) {
                *mods.cooldown.entry(s).or_insert(1.0) *= 100.0 / (100.0 + value);
            } else {
                return false;
            }
        }
    }
    true
}

struct Search<'a> {
    tree: &'a Tree,
    model: &'a ChampionModel<'a>,
    feats: &'a BTreeMap<String, f64>,
    owned: &'a Ranks,
    objective: &'a str,
    base_as: f64,
}

#[derive(Clone)]
struct State {
    ranks: Ranks,
    history: Vec<String>,
    value: f64,
}

impl Search<'_> {
    /// Metrics with only the talents bought on top of what the observed sheet already includes.
    fn metrics(&self, ranks: &Ranks) -> (Metrics, bool) {
        let mut stats = self.model.base.clone();
        let mut mods = Modifiers::default();
        let mut known = false;
        for node in &self.tree.nodes {
            let (new, old) = (paid(node, ranks), paid(node, self.owned));
            if new <= old {
                continue;
            }
            let share = f64::from(new - old) / f64::from(node.costs.iter().sum::<u32>());
            for effect in &node.effects {
                for sentence in effect.split_inclusive(". ") {
                    known |= apply_effect(sentence, share, &mut stats, &mut mods, self.base_as);
                }
            }
        }
        (self.model.evaluate(&stats, &mods), known)
    }

    fn value(&self, ranks: &Ranks, main: usize) -> f64 {
        let (metrics, _) = self.metrics(ranks);
        let mut value = score(self.model.baseline(), metrics, self.objective);
        for node in &self.tree.nodes {
            let bought = paid(node, ranks) - paid(node, self.owned).min(paid(node, ranks));
            if bought == 0 {
                continue;
            }
            let on_path = node.path.is_none() || node.path == Some(main);
            value += f64::from(bought)
                * if on_path {
                    MAIN_PATH_POINT
                } else {
                    OTHER_PATH_POINT
                };
            if on_path && node.kind != NodeKind::Talent && rank(self.owned, &node.id) == 0 {
                value += KEY_NODE;
            }
        }
        value
    }

    /// Beam search by points spent. Every expansion goes through [`next_cost`], so illegal
    /// sequences cannot be produced.
    fn run(&self, start: State, points: u32, main: usize) -> State {
        let mut layers: Vec<Vec<State>> = vec![vec![]; points as usize + 1];
        layers[0].push(start.clone());
        let mut best = start;
        for spent in 0..=points as usize {
            let mut layer = std::mem::take(&mut layers[spent]);
            layer.sort_by(|a, b| {
                b.value
                    .total_cmp(&a.value)
                    .then_with(|| a.history.cmp(&b.history))
            });
            let mut seen: Vec<Ranks> = vec![];
            layer.retain(|s| {
                let fresh = !seen.contains(&s.ranks);
                if fresh {
                    seen.push(s.ranks.clone());
                }
                fresh
            });
            layer.truncate(BEAM);
            if let Some(top) = layer.first().filter(|s| s.value > best.value) {
                best = top.clone();
            }
            for state in &layer {
                for node in &self.tree.nodes {
                    let Ok(cost) = next_cost(self.tree, &state.ranks, self.feats, node) else {
                        continue;
                    };
                    let total = spent + cost as usize;
                    if total > points as usize {
                        continue;
                    }
                    let mut next = state.clone();
                    *next.ranks.entry(node.id.clone()).or_default() += 1;
                    next.history.push(node.id.clone());
                    next.value = self.value(&next.ranks, main);
                    layers[total].push(next);
                }
            }
        }
        best
    }
}

/// Points considered when choosing the main path.
const PATH_LOOKAHEAD: u32 = 10;

/// `horizon`: points beyond the free ones to plan ahead. `path`: force a main path.
pub fn plan(
    catalog: &Catalog,
    player: &Player,
    goals: &Goals,
    champion: &str,
    horizon: u32,
    path: Option<usize>,
) -> Option<TalentPlan> {
    let tree = catalog.trees.get(champion)?;
    let owned: TreeState = player.champions.get(champion)?.tree.clone()?;
    let zone = player
        .team
        .iter()
        .find(|m| m.champion_id == champion)
        .and_then(|m| catalog.zone(m.zone_id.as_deref()?));
    let model = ChampionModel::build(catalog, player, champion, Target::of_zone(zone))?;
    let search = Search {
        tree,
        feats: &owned.feats,
        owned: &owned.ranks,
        objective: goals.objective_for(champion),
        base_as: growth_at(catalog.champions.get(champion)?, "attackSpeed", 1).unwrap_or(0.65),
        model: &model,
    };
    let left = talent_points(500).saturating_sub(owned.spent);
    let free = owned.free().min(left);
    let start = || State {
        ranks: owned.ranks.clone(),
        history: vec![],
        value: 0.0,
    };

    let invested = |p: &usize| path_points(tree, &owned.ranks, *p);
    let committed = (0..tree.paths.len()).max_by_key(|p| (invested(p), std::cmp::Reverse(*p)))?;
    let candidates: Vec<usize> = match path.filter(|p| *p < tree.paths.len()) {
        Some(p) => vec![p],
        None if invested(&committed) >= 6 => vec![committed],
        None => (0..tree.paths.len()).collect(),
    };
    // The path is chosen with a fixed look-ahead, so it does not depend on what is displayed.
    let (main, _) = candidates
        .into_iter()
        .map(|p| {
            let have = tree.paths[p]
                .items
                .iter()
                .filter(|id| player.items.iter().any(|i| &&i.item_id == id))
                .count();
            let state = search.run(start(), (free + PATH_LOOKAHEAD).min(left), p);
            (p, state.value + have as f64 * OWNED_SET_ITEM)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    // Free points first, then the levels to come: "spend now" is the same for every horizon.
    let now = search.run(start(), free, main);
    let spent_now: u32 = tree
        .nodes
        .iter()
        .map(|n| paid(n, &now.ranks) - paid(n, &owned.ranks).min(paid(n, &now.ranks)))
        .sum();
    let points = (free + horizon).min(left).saturating_sub(spent_now);
    let best = search.run(now, points, main);

    // Turn the purchase history into readable steps, merging consecutive ranks.
    let mut steps: Vec<TalentStep> = vec![];
    let mut ranks = owned.ranks.clone();
    let mut total = owned.spent;
    for id in &best.history {
        let node = tree.nodes.iter().find(|n| &n.id == id)?;
        let before = rank(&ranks, id);
        let cost = node.costs[before as usize];
        let (m0, _) = search.metrics(&ranks);
        *ranks.entry(id.clone()).or_default() += 1;
        total += cost;
        let (m1, _) = search.metrics(&ranks);
        let gain = score(m0, m1, search.objective);
        let gain = (gain.abs() > 1e-9).then_some(gain);
        let affordable_now = total <= owned.budget;
        if let Some(last) = steps
            .last_mut()
            .filter(|s| &s.node_id == id && s.affordable_now == affordable_now)
        {
            last.to_rank += 1;
            last.cost += cost;
            last.total_after = total;
            last.at_level = level_for_points(total);
            last.gain = match (last.gain, gain) {
                (None, None) => None,
                (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
            };
            continue;
        }
        steps.push(TalentStep {
            node_id: id.clone(),
            name: node.name.clone(),
            path: node.path.map(|p| tree.paths[p].name.clone()),
            from_rank: before,
            to_rank: before + 1,
            cost,
            total_after: total,
            at_level: level_for_points(total),
            affordable_now,
            gain,
            effects: node.effects.clone(),
        });
    }

    // What stands between the player and the key talents of the chosen path.
    let blocked = tree
        .nodes
        .iter()
        .filter(|n| n.path == Some(main) && n.kind != NodeKind::Talent)
        .filter_map(|n| match next_cost(tree, &ranks, &owned.feats, n) {
            Err(blocker @ (Blocker::Feat { .. } | Blocker::Gate { .. }))
                if rank(&ranks, &n.id) == 0 =>
            {
                Some(BlockedNode {
                    node_id: n.id.clone(),
                    name: n.name.clone(),
                    blocker,
                })
            }
            _ => None,
        })
        .take(4)
        .collect();

    let chosen = &tree.paths[main];
    Some(TalentPlan {
        champion_id: champion.to_owned(),
        free: owned.free(),
        spent: owned.spent,
        budget: owned.budget,
        path: chosen.name.clone(),
        path_summary: chosen.summary.clone(),
        path_items: chosen.items.clone(),
        ranks: owned.ranks.clone(),
        steps,
        blocked,
    })
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SimulatedNode {
    pub node_id: String,
    pub rank: u32,
    /// Cost of the next rank, when it is legal.
    pub next_cost: Option<u32>,
    pub blocker: Option<Blocker>,
}

/// Result of replaying a purchase sequence. Nothing is sent to the game.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Simulation {
    /// Purchases that were accepted, in order.
    pub history: Vec<String>,
    pub spent: u32,
    pub budget: u32,
    pub level_needed: u32,
    pub nodes: Vec<SimulatedNode>,
    pub damage_change: Option<f64>,
    pub endurance_change: Option<f64>,
}

const MAX_SIMULATED: usize = 600;

pub fn simulate(
    catalog: &Catalog,
    player: &Player,
    champion: &str,
    history: &[String],
) -> Option<Simulation> {
    let tree = catalog.trees.get(champion)?;
    let owned = player
        .champions
        .get(champion)
        .and_then(|c| c.tree.clone())
        .unwrap_or_default();
    let mut ranks = owned.ranks.clone();
    let mut spent = owned.spent;
    let mut accepted = vec![];
    for id in history.iter().take(MAX_SIMULATED) {
        let Some(node) = tree.nodes.iter().find(|n| &n.id == id) else {
            break;
        };
        let Ok(cost) = next_cost(tree, &ranks, &owned.feats, node) else {
            break;
        };
        spent += cost;
        *ranks.entry(id.clone()).or_default() += 1;
        accepted.push(id.clone());
    }
    let change = ChampionModel::build(catalog, player, champion, Target::default()).and_then(|m| {
        let search = Search {
            tree,
            model: &m,
            feats: &owned.feats,
            owned: &owned.ranks,
            objective: "balanced",
            base_as: growth_at(catalog.champions.get(champion)?, "attackSpeed", 1).unwrap_or(0.65),
        };
        let (after, known) = search.metrics(&ranks);
        let before = m.baseline();
        known.then(|| {
            (
                after.damage / before.damage.max(1e-9) - 1.0,
                after.endurance / before.endurance.max(1e-9) - 1.0,
            )
        })
    });
    Some(Simulation {
        history: accepted,
        spent,
        budget: owned.budget,
        level_needed: level_for_points(spent),
        nodes: tree
            .nodes
            .iter()
            .map(|n| {
                let next = next_cost(tree, &ranks, &owned.feats, n);
                SimulatedNode {
                    node_id: n.id.clone(),
                    rank: rank(&ranks, &n.id),
                    next_cost: next.as_ref().ok().copied(),
                    blocker: next.err(),
                }
            })
            .collect(),
        damage_change: change.map(|c| c.0),
        endurance_change: change.map(|c| c.1),
    })
}
