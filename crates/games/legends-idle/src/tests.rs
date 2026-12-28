//! End-to-end advisor tests over synthetic data. The ruleset below is invented except for the
//! published craft tables; no wiki content is embedded.

use crate::catalog::*;
use crate::state::*;
use crate::talents::{self, Blocker, next_cost};
use crate::{GAME_ID, LegendsIdle, analyse, formulas};
use idle_core::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const NOW: Millis = 1_800_000_000_000;

fn node(
    id: &str,
    path: Option<usize>,
    row: u32,
    kind: NodeKind,
    gate: u32,
    costs: Vec<u32>,
    effect: &str,
) -> TalentNode {
    TalentNode {
        id: id.into(),
        name: format!("Talento {id}"),
        skill: "Passiva".into(),
        path,
        row,
        kind,
        gate,
        costs,
        effects: vec![effect.into()],
        feat: None,
        synergies: vec![],
    }
}

fn tree(champion: &str) -> Tree {
    let mut nodes = vec![node(
        "root",
        None,
        0,
        NodeKind::Talent,
        0,
        vec![1; 10],
        "Ao acertar: brilha.",
    )];
    for (p, prefix) in ["x", "y", "z"].iter().enumerate() {
        let n = |i: u32| format!("{prefix}{i}");
        let path = Some(p);
        nodes.push(node(
            &n(1),
            path,
            1,
            NodeKind::Talent,
            0,
            vec![1; 6],
            "Dano de ataque +6%.",
        ));
        nodes.push(node(
            &n(2),
            path,
            1,
            NodeKind::Talent,
            0,
            vec![1; 6],
            "Vida máxima +8%.",
        ));
        nodes.push(node(
            &n(3),
            path,
            2,
            NodeKind::Talent,
            6,
            vec![1; 6],
            "Dano com Q +10%.",
        ));
        let mut technique = node(
            &n(5),
            path,
            3,
            NodeKind::Technique,
            14,
            vec![4; 3],
            "Ao usar Q: acontece algo.",
        );
        technique.feat = Some(Feat {
            text: "Abata 3.000 monstros com Q".into(),
            metric: Some("kill:q".into()),
            target: 3000.0,
        });
        nodes.push(technique);
        nodes.push(node(
            &n(8),
            path,
            5,
            NodeKind::Stance,
            12,
            vec![7; 3],
            "Todo dano +9%.",
        ));
        nodes.push(node(
            &n(9),
            path,
            5,
            NodeKind::Stance,
            12,
            vec![7; 3],
            "Dano recebido −9%.",
        ));
    }
    Tree {
        champion: champion.into(),
        paths: ["Lâmina", "Vento", "Muralha"]
            .iter()
            .map(|name| TalentPath {
                name: (*name).into(),
                summary: "Sintético".into(),
                items: vec!["infinity-edge".into()],
            })
            .collect(),
        nodes,
        combos: vec![],
    }
}

fn champion(id: &str) -> Champion {
    let line = |a: f64, b: f64| vec![(1, a), (20, b), (100, b * 1.05), (500, b * 1.1)];
    Champion {
        id: id.into(),
        name: id.to_uppercase(),
        growth: BTreeMap::from([
            ("ad".into(), line(60.0, 170.0)),
            ("hp".into(), line(600.0, 1700.0)),
            ("armor".into(), line(30.0, 55.0)),
            ("mr".into(), line(30.0, 42.0)),
            ("attackSpeed".into(), line(0.65, 0.75)),
            ("critDamage".into(), line(1.9, 1.9)),
        ]),
        abilities: vec![Ability {
            slot: "q".into(),
            cooldown: vec![4.0],
            damage: vec![DamagePart {
                kind: "physical".into(),
                flat: vec![20.0, 45.0],
                ad: vec![1.0],
                ..Default::default()
            }],
        }],
        ..Default::default()
    }
}

fn zone(id: &str, levels: (u32, u32), opens_at: u32, xp: f64, hp: f64) -> Zone {
    Zone {
        id: id.into(),
        slug: id.into(),
        name: format!("Zona {id}"),
        kind: "Rota".into(),
        levels,
        opens_at,
        monsters: vec![ZoneMonster {
            name: "Tropa".into(),
            health: (hp, hp * 2.0),
            damage: (5.0, 10.0),
            armor: 10.0,
            ..Default::default()
        }],
        kills_per_item: Some((50.0, 60.0)),
        yields: ["yone", "yasuo"]
            .iter()
            .map(|c| {
                (
                    (*c).into(),
                    ZoneYield {
                        xp: (xp, xp * 2.0),
                        gold: (xp / 8.0, xp / 4.0),
                    },
                )
            })
            .collect(),
    }
}

fn knowledge() -> Arc<KnowledgeSet> {
    fn entity<T: serde::Serialize>(kind: &str, id: &str, data: &T) -> KnowledgeEntity {
        KnowledgeEntity {
            kind: kind.into(),
            id: id.into(),
            name: id.into(),
            url: "https://example.test".into(),
            search_text: String::new(),
            data: serde_json::to_value(data).unwrap(),
        }
    }
    let mut entities = vec![entity("rules", "craft", &formulas::tests::rules())];
    for id in ["yone", "yasuo"] {
        entities.push(entity("champion", id, &champion(id)));
        entities.push(entity("tree", id, &tree(id)));
    }
    for z in [
        zone("bottom-lane", (1, 25), 1, 80.0, 900.0),
        zone("mid-lane", (15, 45), 13, 170.0, 2200.0),
        zone("blue-krugs", (30, 65), 26, 400.0, 6000.0),
    ] {
        entities.push(entity("zone", &z.id, &z));
    }
    for (id, tier, special) in [
        ("dagger", "basic", false),
        ("long-sword", "basic", false),
        ("pickaxe", "basic", false),
        ("boots", "boots", false),
        ("berserkers-greaves", "boots", false),
        ("serrated-dirk", "epic", true),
        ("noonquiver", "epic", false),
        ("giants-belt", "epic", false),
        ("chain-vest", "epic", false),
        ("negatron-cloak", "epic", false),
        ("infinity-edge", "legendary", true),
        ("amplifying-tome", "basic", false),
        ("ruby-crystal", "basic", false),
    ] {
        entities.push(entity(
            "item",
            id,
            &ItemDefinition {
                id: id.into(),
                name: id.into(),
                tier: tier.into(),
                first_band: 1,
                special: if special {
                    vec!["Efeito".into()]
                } else {
                    vec![]
                },
                stats: Stats::from([("ad".into(), 10.0)]),
                zones: vec!["blue-krugs".into()],
                ..Default::default()
            },
        ));
    }
    Arc::new(KnowledgeSet {
        version: "test".into(),
        collected_at: NOW,
        entities,
    })
}

/// Applies snapshots the way storage does: newest section wins.
fn context(snapshots: &[RawSnapshot]) -> AdvisorContext {
    let mut sections: BTreeMap<String, Section> = BTreeMap::new();
    let mut sessions = vec![];
    for raw in snapshots {
        let normalized = LegendsIdle::default().validate_snapshot(raw).unwrap();
        for (name, section) in normalized.sections {
            if sections
                .get(&name)
                .is_none_or(|s| s.observed_at <= section.observed_at)
            {
                sections.insert(name, section);
            }
        }
        sessions.extend(normalized.sessions);
    }
    AdvisorContext {
        profile_id: "p".into(),
        snapshot_id: "s".into(),
        sections,
        sessions,
        goals: Goals {
            objective: "xp".into(),
            ..Default::default()
        },
        knowledge: knowledge(),
        now: NOW,
    }
}

fn demo() -> AdvisorContext {
    context(&LegendsIdle::default().demo_snapshots(NOW))
}

fn load(context: &AdvisorContext) -> (Catalog, Player) {
    let catalog = Catalog::load(&context.knowledge);
    let player = Player::load(context, &catalog);
    (catalog, player)
}

fn raw(sections: Value) -> RawSnapshot {
    serde_json::from_value(json!({
        "gameId": GAME_ID, "schemaVersion": 1, "accountKey": "k", "eventId": "e",
        "capturedAt": NOW, "source": "live", "sections": sections
    }))
    .unwrap()
}

#[test]
fn demo_account_is_fully_understood_and_marked() {
    let snapshots = LegendsIdle::default().demo_snapshots(NOW);
    assert_eq!(snapshots.len(), 3);
    for s in &snapshots {
        assert_eq!(s.source, DataSource::Demo);
        assert!(
            LegendsIdle::default()
                .validate_snapshot(s)
                .unwrap()
                .warnings
                .is_empty()
        );
    }
}

#[test]
fn no_item_is_promised_twice_and_slots_are_respected() {
    let ctx = demo();
    let (catalog, player) = load(&ctx);
    let analysis = analyse(&ctx, &catalog, &player);
    assert_eq!(analysis.gear.len(), 2);
    let mut seen = BTreeSet::new();
    for plan in &analysis.gear {
        assert!(
            !plan.swaps.is_empty(),
            "{} should improve",
            plan.champion_id
        );
        assert!(plan.proposed.iter().filter(|i| !i.is_boots()).count() <= 6);
        assert!(plan.proposed.iter().filter(|i| i.is_boots()).count() <= 1);
        let mut definitions = BTreeSet::new();
        for item in &plan.proposed {
            assert!(seen.insert(item.id.clone()), "{} promised twice", item.id);
            assert!(definitions.insert(item.item_id.clone()), "two copies worn");
            assert!(
                player.items.iter().any(|i| i.id == item.id),
                "invented item"
            );
            assert!(item.band().is_none_or(|b| b <= plan.level));
        }
    }
    // Band 50 legendary: owned, but level 18 cannot wear it.
    assert!(!seen.iter().any(|id| {
        player
            .items
            .iter()
            .any(|i| &i.id == id && i.item_id == "infinity-edge")
    }));
}

#[test]
fn craft_never_uses_reserved_or_protected_items_nor_exceeds_the_budget() {
    let mut ctx = demo();
    ctx.goals.reserves.insert("gold".into(), 80_000.0);
    ctx.sections.insert(
        "materials".into(),
        Section {
            observed_at: NOW,
            source: DataSource::Manual,
            completeness: Completeness::Complete,
            data: json!({ "essence": { "C": 4, "B": 3 } }),
        },
    );
    let (catalog, player) = load(&ctx);
    let analysis = analyse(&ctx, &catalog, &player);
    let plan = &analysis.craft;
    assert_eq!(plan.spendable, 12_000.0);
    let worn: BTreeSet<&str> = analysis
        .gear
        .iter()
        .flat_map(|g| g.proposed.iter().map(|i| i.id.as_str()))
        .collect();
    let (mut gold, mut essence, mut used) = (0.0, BTreeMap::<String, u32>::new(), BTreeSet::new());
    for option in plan.options.iter().filter(|o| o.order.is_some()) {
        gold += option
            .worst_gold
            .expect("planned steps have a known worst case");
        if let Some(e) = &option.essence {
            *essence.entry(e.quality.clone()).or_default() += e.worst.unwrap();
        }
        for item in &option.items {
            assert!(used.insert(item.id.clone()), "item used by two operations");
            if option.kind == crate::ornn::CraftKind::Merge {
                assert!(!item.locked && item.worn_by.is_none() && !worn.contains(item.id.as_str()));
            }
        }
    }
    assert!(gold <= plan.spendable);
    assert!(essence.get("C").copied().unwrap_or(0) <= 4);
    assert!(essence.get("B").copied().unwrap_or(0) <= 3);
    let refining = plan
        .options
        .iter()
        .filter(|o| o.kind == crate::ornn::CraftKind::Refine)
        .count();
    assert!(refining + plan.passing.len() > 0);
}

#[test]
fn unknown_essence_blocks_refining_instead_of_guessing() {
    let ctx = demo();
    let (catalog, player) = load(&ctx);
    let plan = analyse(&ctx, &catalog, &player).craft;
    for option in plan
        .options
        .iter()
        .filter(|o| o.kind == crate::ornn::CraftKind::Refine)
    {
        assert!(option.order.is_none());
        assert!(!option.blockers.is_empty());
    }
}

#[test]
fn protected_items_are_never_discarded() {
    let ctx = demo();
    let (catalog, player) = load(&ctx);
    use crate::inventory::Destination::*;
    for sorted in analyse(&ctx, &catalog, &player).inventory {
        let i = &sorted.item;
        if i.is_gear() && (i.locked || i.worn_by.is_some()) {
            assert!(
                !matches!(sorted.destination, Sell | Melt | Merge),
                "{} discarded",
                i.label()
            );
        }
    }
}

#[test]
fn talent_plans_are_always_legal() {
    let ctx = demo();
    let (catalog, player) = load(&ctx);
    let tree = &catalog.trees["yone"];
    let state = player.champions["yone"].tree.clone().unwrap();
    for horizon in [0, 5, 10, 25] {
        for path in [None, Some(0), Some(1), Some(2)] {
            let plan = talents::plan(&catalog, &player, &ctx.goals, "yone", horizon, path).unwrap();
            let mut ranks = state.ranks.clone();
            let mut spent = state.spent;
            for step in &plan.steps {
                let node = tree.nodes.iter().find(|n| n.id == step.node_id).unwrap();
                for _ in step.from_rank..step.to_rank {
                    spent += next_cost(tree, &ranks, &state.feats, node).expect("illegal purchase");
                    *ranks.entry(node.id.clone()).or_default() += 1;
                }
                assert_eq!(spent, step.total_after);
                assert!(!step.affordable_now || spent <= state.budget);
                assert!(formulas::talent_points(step.at_level) >= spent);
            }
            assert!(spent <= state.budget + horizon);
            assert!(!plan.steps.is_empty());
        }
    }
}

#[test]
fn spending_now_does_not_depend_on_the_horizon() {
    let ctx = demo();
    let (catalog, player) = load(&ctx);
    let now = |horizon| {
        let plan = talents::plan(&catalog, &player, &ctx.goals, "yone", horizon, None).unwrap();
        let steps = plan.steps.into_iter().filter(|s| s.affordable_now);
        (
            plan.path,
            steps.map(|s| (s.node_id, s.to_rank)).collect::<Vec<_>>(),
        )
    };
    assert!(!now(0).1.is_empty());
    for horizon in [5, 10, 25] {
        assert_eq!(now(0), now(horizon));
    }
}

#[test]
fn talent_blockers_are_specific() {
    let tree = tree("yone");
    let find = |id: &str| tree.nodes.iter().find(|n| n.id == id).unwrap();
    let ranks = |list: &[(&str, u32)]| {
        list.iter()
            .map(|(k, v)| ((*k).to_owned(), *v))
            .collect::<BTreeMap<_, _>>()
    };
    let none = BTreeMap::new();
    assert_eq!(
        next_cost(&tree, &ranks(&[("x1", 6)]), &none, find("x1")),
        Err(Blocker::MaxRank)
    );
    assert_eq!(
        next_cost(&tree, &ranks(&[("x1", 5)]), &none, find("x3")),
        Err(Blocker::Gate { need: 6, have: 5 })
    );
    // Points in another path do not open the row.
    assert_eq!(
        next_cost(&tree, &ranks(&[("y1", 6)]), &none, find("x3")),
        Err(Blocker::Gate { need: 6, have: 0 })
    );
    let full = ranks(&[("x1", 6), ("x2", 6), ("x3", 6), ("x8", 1)]);
    assert!(matches!(
        next_cost(&tree, &full, &none, find("x9")),
        Err(Blocker::Exclusive { .. })
    ));
    // An unseen counter blocks: it is not assumed to be complete.
    assert!(matches!(
        next_cost(&tree, &full, &none, find("x5")),
        Err(Blocker::Feat { progress: None, .. })
    ));
    let feats = BTreeMap::from([("kill:q".to_owned(), 3000.0)]);
    assert_eq!(next_cost(&tree, &full, &feats, find("x5")), Ok(4));
}

#[test]
fn hunts_keep_observed_and_estimated_apart() {
    let ctx = demo();
    let (catalog, player) = load(&ctx);
    let plan = crate::hunt::plan(&ctx, &catalog, &player, "yone");
    let zone = |id: &str| plan.zones.iter().find(|z| z.zone_id == id).unwrap();
    let here = zone("mid-lane");
    assert!(here.current && here.observed.is_some() && here.estimated_xp.is_none());
    let locked = zone("blue-krugs");
    assert_eq!(locked.fit, crate::hunt::ZoneFit::Locked);
    assert!(locked.observed.is_none() && locked.estimated_xp.is_none());
    // Yasuo was never measured: nothing is estimated for him.
    let other = crate::hunt::plan(&ctx, &catalog, &player, "yasuo");
    assert!(
        other
            .zones
            .iter()
            .all(|z| z.observed.is_none() && z.estimated_xp.is_none())
    );
}

#[test]
fn recommendations_follow_the_contract_and_react_to_changes() {
    let game = LegendsIdle::default();
    let mut ctx = demo();
    let recs = game.recommend(&ctx).unwrap();
    let ids: BTreeSet<_> = recs.iter().map(|r| r.id.clone()).collect();
    assert_eq!(ids.len(), recs.len(), "duplicated ids");
    for category in [
        Category::Gear,
        Category::Talent,
        Category::Hunt,
        Category::Inventory,
        Category::Progression,
    ] {
        assert!(
            recs.iter().any(|r| r.category == category),
            "missing {category:?}"
        );
    }
    for r in &recs {
        assert!(
            !r.steps.is_empty() && !r.reason.is_empty() && !r.sources.is_empty(),
            "{}",
            r.title
        );
        assert!(
            r.data_observed_at > 0,
            "{} has no observation time",
            r.title
        );
    }
    let idle = recs.iter().find(|r| r.title.contains("parado")).unwrap();
    assert_eq!(
        (idle.priority, idle.champion_ids.as_slice()),
        (Priority::Critical, ["yasuo".to_owned()].as_slice())
    );

    ctx.goals.objective = "afk".into();
    let afk = game.recommend(&ctx).unwrap();
    assert_ne!(
        recs.iter().map(|r| &r.reason).collect::<Vec<_>>(),
        afk.iter().map(|r| &r.reason).collect::<Vec<_>>()
    );
    ctx.now += 3 * 86_400_000;
    let stale = game.recommend(&ctx).unwrap();
    assert!(stale.iter().all(|r| r.confidence <= Confidence::Low));
}

#[test]
fn works_with_nothing_but_partial_data() {
    let mut ctx = context(&[raw(
        json!({ "champions": { "champions": [{ "id": "yone", "level": 3, "power": 10, "worn": [] }] } }),
    )]);
    LegendsIdle::default().recommend(&ctx).unwrap();
    let overview = LegendsIdle::default()
        .view("overview", &ctx, &Value::Null)
        .unwrap();
    assert!(
        overview["potions"].is_null(),
        "an unread bag is not an empty bag"
    );
    ctx.knowledge = Arc::new(KnowledgeSet::default());
    let game = LegendsIdle::default();
    game.recommend(&ctx).unwrap();
    for view in ["overview", "inventory", "ornn", "hunts"] {
        game.view(view, &ctx, &Value::Null).unwrap();
    }
    game.view("build", &ctx, &json!({ "championId": "yone" }))
        .unwrap();
    assert!(game.coverage(&ctx).iter().any(|f| !f.available));
}

#[test]
fn hostile_snapshots_are_rejected_or_contained() {
    let game = LegendsIdle::default();
    for bad in [
        json!({ "me": {} }),
        json!({ "me": { "character": { "championId": "../x", "level": 1 } } }),
        json!({ "me": { "character": { "championId": "yone", "level": -1 } } }),
        json!({ "champions": "nope" }),
        json!({ "bank": [{ "id": "1", "quality": "Z" }] }),
        json!({ "other": 1 }),
    ] {
        assert!(game.validate_snapshot(&raw(bad.clone())).is_err(), "{bad}");
    }
    let mut wrong = raw(json!({ "champions": [] }));
    wrong.schema_version = 9;
    assert!(matches!(
        game.validate_snapshot(&wrong),
        Err(GameError::UnsupportedSchema { .. })
    ));

    // Malformed entries degrade the section instead of losing it.
    let ok = game
        .validate_snapshot(&raw(json!({ "me": { "character": {
            "championId": "yone", "level": 5, "gold": 10,
            "inventory": [{ "id": "a", "itemId": "x", "tier": "basic", "quality": "C" }, { "id": 7 }]
        } } })))
        .unwrap();
    assert_eq!(ok.sections["inventory"].completeness, Completeness::Partial);
    assert!(!ok.warnings.is_empty());
}

#[test]
fn newer_ownership_wins_between_sections() {
    let item = |id: &str, equipped: bool| json!({ "id": id, "itemId": "dagger", "tier": "basic", "quality": "C", "equipped": equipped, "stats": {} });
    let mut old = raw(
        json!({ "me": { "character": { "championId": "yone", "level": 5, "inventory": [item("a", true), item("b", false)] } } }),
    );
    old.captured_at = NOW - 1000;
    let new = raw(json!({ "champions": [
        { "id": "yone", "level": 5, "worn": [] },
        { "id": "yasuo", "level": 5, "worn": [{ "id": "b", "itemId": "dagger", "quality": "C", "refine": 2 }] }
    ] }));
    let ctx = context(&[old, new]);
    let (_, player) = load(&ctx);
    let owner = |id: &str| {
        player
            .items
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .worn_by
            .clone()
    };
    assert_eq!(player.items.len(), 2);
    assert_eq!(owner("a"), None);
    assert_eq!(owner("b").as_deref(), Some("yasuo"));
}

#[test]
fn simulator_accepts_only_legal_purchases() {
    let ctx = demo();
    let (catalog, player) = load(&ctx);
    let run = |h: &[&str]| {
        let h: Vec<String> = h.iter().map(|s| (*s).to_owned()).collect();
        talents::simulate(&catalog, &player, "yone", &h).unwrap()
    };
    let start = run(&[]);
    assert_eq!((start.spent, start.budget), (11, 18));
    assert_eq!(start.nodes.len(), catalog.trees["yone"].nodes.len());
    let legal = run(&["x3", "x3"]);
    assert_eq!(legal.spent, 13);
    assert_eq!(
        legal.nodes.iter().find(|n| n.node_id == "x3").unwrap().rank,
        2
    );
    // The technique needs a feat that is not complete; everything after it is dropped too.
    assert_eq!(run(&["x3", "x5", "x3"]).history, ["x3"]);
    assert_eq!(run(&["nope"]).history.len(), 0);
}

#[test]
fn comparison_is_antisymmetric_in_direction() {
    let ctx = demo();
    let (catalog, player) = load(&ctx);
    let id = |item: &str| {
        player
            .items
            .iter()
            .find(|i| i.item_id == item)
            .unwrap()
            .id
            .clone()
    };
    let compare = |left: String, right: String| {
        crate::views::compare(
            &catalog,
            &player,
            &crate::views::CompareParams {
                champion_id: "yone".into(),
                left,
                right,
            },
        )
        .unwrap()
    };
    let up = compare(id("long-sword"), id("serrated-dirk"));
    let down = compare(id("serrated-dirk"), id("long-sword"));
    assert!(up.damage_change.unwrap() > 0.0 && down.damage_change.unwrap() < 0.0);
    assert!(!up.unevaluated.is_empty());
}

/// Deterministic generator: failures are reproducible from the seed.
struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

#[test]
fn random_accounts_never_break_the_invariants() {
    const DEFINITIONS: [(&str, &str); 7] = [
        ("long-sword", "basic"),
        ("dagger", "basic"),
        ("boots", "boots"),
        ("berserkers-greaves", "boots"),
        ("giants-belt", "epic"),
        ("serrated-dirk", "epic"),
        ("infinity-edge", "legendary"),
    ];
    let base = demo();
    for seed in 1..=150u64 {
        let mut rng = Rng(seed * 0x9E37_79B9);
        let gold = rng.below(300_000) as f64;
        let reserve = rng.below(200_000) as f64;
        let items: Vec<Value> = (0..rng.below(40))
            .map(|i| {
                let (id, tier) = DEFINITIONS[rng.below(7) as usize];
                json!({
                    "id": format!("i{i}"), "itemId": id, "name": id, "tier": tier,
                    "quality": QUALITIES[rng.below(7) as usize], "refine": rng.below(11),
                    "stats": { "ad": rng.below(60), "hp": rng.below(400) },
                    "band": { "born": *[1, 10, 20, 50].get(rng.below(4) as usize).unwrap(), "raised": 1 },
                    "locked": rng.below(5) == 0, "bought": rng.below(6) == 0, "sellValue": 10,
                })
            })
            .collect();
        let mut ctx = base.clone();
        let snapshot = raw(json!({ "me": { "character": {
            "championId": "yone", "level": 18, "gold": gold, "inventory": items
        } } }));
        let fresh = LegendsIdle::default().validate_snapshot(&snapshot).unwrap();
        ctx.sections.extend(fresh.sections);
        ctx.goals.reserves.insert("gold".into(), reserve);
        let essence: BTreeMap<&str, u64> = ["C", "B", "A", "S", "SS"]
            .into_iter()
            .map(|q| (q, rng.below(60)))
            .collect();
        let mut materials = raw(json!({ "materials": { "essence": essence } }));
        materials.source = DataSource::Manual;
        ctx.sections.extend(
            LegendsIdle::default()
                .validate_snapshot(&materials)
                .unwrap()
                .sections,
        );

        let (catalog, player) = load(&ctx);
        let analysis = analyse(&ctx, &catalog, &player);
        let mut promised = BTreeSet::new();
        for plan in &analysis.gear {
            assert!(
                plan.proposed.iter().filter(|i| !i.is_boots()).count() <= 6,
                "seed {seed}"
            );
            assert!(
                plan.proposed.iter().filter(|i| i.is_boots()).count() <= 1,
                "seed {seed}"
            );
            for item in &plan.proposed {
                assert!(
                    promised.insert(item.id.clone()),
                    "seed {seed}: {} twice",
                    item.id
                );
            }
        }
        let mut spent = 0.0;
        let mut essences = BTreeMap::<String, u64>::new();
        let mut used = BTreeSet::new();
        for step in analysis.craft.options.iter().filter(|o| o.order.is_some()) {
            spent += step.worst_gold.unwrap();
            if let Some(e) = &step.essence {
                *essences.entry(e.quality.clone()).or_default() += u64::from(e.worst.unwrap());
            }
            for item in &step.items {
                assert!(
                    used.insert(item.id.clone()),
                    "seed {seed}: {} used twice",
                    item.id
                );
            }
            if step.kind == crate::ornn::CraftKind::Merge {
                for item in &step.items {
                    assert!(
                        !item.locked && !item.bought && item.refine == 0,
                        "seed {seed}"
                    );
                    assert!(!promised.contains(&item.id), "seed {seed}");
                }
            }
        }
        assert!(
            spent <= (gold - reserve).max(0.0),
            "seed {seed}: over budget"
        );
        for (quality, amount) in essences {
            assert!(
                amount <= essence[quality.as_str()],
                "seed {seed}: essence {quality}"
            );
        }
    }
}

#[test]
fn opening_the_bag_reads_bank_materials_and_the_whole_team() {
    let item = json!({"id": "w1", "itemId": "sword", "name": "Espada", "tier": "basic", "quality": "B",
        "stats": {"ad": 12.5}, "equipped": true});
    let sections = json!({
        "champions": {"champions": [{"id": "ana", "level": 9, "power": 1.0,
            "worn": [{"id": "w1", "itemId": "sword", "quality": "B", "refine": 0}]}]},
        "gear": {"ana": {"worn": [item]}},
        "trees": {"ana": {"ranks": {"root": 1}, "budget": 9, "spent": 1, "feats": {}}},
        "vault": {"items": [{"id": "b1", "itemId": "axe", "name": "Machado", "tier": "epic", "quality": "A", "stats": {}}],
            "materials": {"essence-ss": 2, "essence_c": 7, "coin-hextech": 1}},
    });
    let (_, player) = load(&context(&[raw(sections)]));
    let worn: Vec<_> = player.worn("ana").collect();
    assert!(worn[0].stats_observed && worn[0].stats["ad"] == 12.5);
    assert_eq!(player.champions["ana"].tree.as_ref().unwrap().free(), 8);
    assert!(
        player
            .items
            .iter()
            .any(|i| i.id == "b1" && i.location == "bank")
    );
    let materials = player.materials.unwrap();
    assert_eq!((materials.essence["SS"], materials.essence["C"]), (2, 7));
    assert_eq!(materials.others["coin-hextech"], 1);
}

#[test]
fn an_empty_material_list_means_zero_and_a_new_format_means_unknown() {
    let vault = |materials: Value| {
        load(&context(&[raw(
            json!({"vault": {"items": [], "materials": materials}}),
        )]))
        .1
    };
    assert_eq!(vault(json!({})).materials, Some(Materials::default()));
    assert_eq!(vault(json!({"essence-c": {"n": 1}})).materials, None);
    assert_eq!(vault(json!({"essence-new": 4})).materials, None);
}

fn hunt_session(zone: &str, hours: f64, xp_per_hour: f64) -> ActivitySession {
    let length = (hours * 3_600_000.0) as Millis;
    ActivitySession {
        actor_id: "yone".into(),
        place_id: zone.into(),
        started_at: NOW - length,
        last_at: NOW,
        metrics: [("xp".to_owned(), xp_per_hour * hours)].into(),
        context: json!({ "level": 33 }),
        source: DataSource::Live,
    }
}

#[test]
fn a_few_minutes_of_hunting_never_decide_the_zone() {
    let game = LegendsIdle::default();
    let mut ctx = demo();
    let team = &mut ctx.sections.get_mut("team").unwrap().data;
    let member = team
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|m| m["championId"] == "yone")
        .unwrap();
    member["level"] = json!(33);
    member["hunting"] = json!(true);
    member["zoneId"] = json!("blue-krugs");
    let moves = |ctx: &AdvisorContext| {
        game.recommend(ctx)
            .unwrap()
            .into_iter()
            .any(|r| r.category == Category::Hunt && r.title.contains("mid-lane"))
    };
    let mid = hunt_session("mid-lane", 8.0, 206_000.0);
    ctx.sessions = vec![hunt_session("blue-krugs", 0.053, 160_000.0), mid.clone()];
    assert!(!moves(&ctx), "three minutes are not evidence");
    ctx.sessions = vec![hunt_session("blue-krugs", 0.5, 160_000.0), mid];
    assert!(moves(&ctx), "half an hour is");
}

fn team_update(at: Millis, focused: bool, level: u32, xp: f64, zone: &str) -> NormalizedSnapshot {
    normalize(&RawSnapshot {
        game_id: GAME_ID.into(),
        schema_version: SCHEMA,
        account_key: "a".into(),
        display_name: None,
        event_id: at.to_string(),
        captured_at: at,
        source: DataSource::Live,
        sections: [(
            "team".to_owned(),
            json!([{ "championId": "yasuo", "level": level, "xp": xp, "xpToLevel": 1000.0,
                     "hunting": true, "focused": focused, "zoneId": zone }]),
        )]
        .into(),
    })
    .unwrap()
}

#[test]
fn champions_out_of_focus_are_measured_by_their_xp() {
    let mut known = BTreeMap::new();
    let mut sessions: Vec<ActivitySession> = vec![];
    let mut feed = |mut update: NormalizedSnapshot| {
        crate::pace::track(&known, &sessions, &mut update);
        known = update.sections.clone();
        for s in update.sessions {
            sessions.retain(|o| o.started_at != s.started_at);
            sessions.push(s);
        }
        sessions.clone()
    };
    feed(team_update(NOW, false, 34, 100.0, "blue-krugs"));
    feed(team_update(NOW + 60_000, false, 34, 400.0, "blue-krugs"));
    let two = feed(team_update(NOW + 120_000, false, 34, 900.0, "blue-krugs"));
    assert_eq!(two.len(), 1);
    assert_eq!(two[0].metrics["xp"], 800.0);
    assert_eq!(two[0].last_at - two[0].started_at, 120_000);
    // Level up: the rest of the old level plus what the new one shows.
    let up = feed(team_update(NOW + 180_000, false, 35, 50.0, "blue-krugs"));
    assert_eq!(up.last().unwrap().metrics["xp"], 150.0);
    // Another zone, a long silence and focus never extend a measurement.
    let n = up.len();
    assert_eq!(
        feed(team_update(NOW + 240_000, false, 35, 90.0, "mid-lane")).len(),
        n
    );
    assert_eq!(
        feed(team_update(NOW + 9_240_000, false, 35, 95.0, "mid-lane")).len(),
        n
    );
    assert_eq!(
        feed(team_update(NOW + 9_250_000, true, 35, 99.0, "mid-lane")).len(),
        n
    );

    // The game's own report includes that time: nothing is counted twice.
    let mut report = hunt_session("blue-krugs", 1.0, 1.0);
    report.actor_id = "yasuo".into();
    report.last_at = NOW + 120_000;
    let all = [two[0].clone(), report];
    assert_eq!(crate::pace::without_overlap(&all).count(), 1);
    assert_eq!(crate::pace::without_overlap(&all[..1]).count(), 1);
}

#[test]
fn excess_critical_chance_and_the_q_count_for_yasuo_and_yone() {
    use crate::model::{ChampionModel, Modifiers, Target};
    let ctx = demo();
    let (catalog, mut player) = load(&ctx);
    player.telemetry.clear();
    let gain = |id: &str, key: &str, from: f64, to: f64| {
        let model = ChampionModel::build(&catalog, &player, id, Target::default()).unwrap();
        let with = |value: f64| {
            let mut stats = model.base.clone();
            stats.insert(key.into(), value);
            model.evaluate(&stats, &Modifiers::default()).damage
        };
        with(to) / with(from)
    };
    assert!(
        gain("yone", "critChance", 0.5, 0.7) > 1.0,
        "excess becomes damage"
    );
    assert!(gain("yone", "attackSpeed", 0.7, 1.0) > 1.0);
}

/// Yone wears one item and owns `spares` (id, definition, letter, tier) in the bag.
fn with_spares(
    essence: Value,
    spares: &[(&str, &str, &str, &str)],
) -> (Catalog, Player, AdvisorContext) {
    let mut ctx = demo();
    ctx.goals.reserves.clear();
    ctx.sections.insert(
        "materials".into(),
        Section {
            observed_at: NOW,
            source: DataSource::Manual,
            completeness: Completeness::Complete,
            data: json!({ "essence": essence }),
        },
    );
    let (catalog, mut player) = load(&ctx);
    player.account.gold = Some(5_000_000.0);
    player.items.retain(|i| i.worn_by.is_some());
    for item in &mut player.items {
        item.quality = "A".into();
        item.tier = "epic".into();
        item.refine = 0;
    }
    for (id, item_id, quality, tier) in spares {
        player.items.push(Item {
            id: (*id).into(),
            item_id: (*item_id).into(),
            name: (*item_id).into(),
            quality: (*quality).into(),
            tier: (*tier).into(),
            count: 1,
            band_born: Some(1),
            sell_value: Some(1000.0),
            location: "bag".into(),
            // Useless for a fighter whatever the letter.
            stats: Stats::from([("mana".into(), 100.0)]),
            stats_observed: true,
            ..Default::default()
        });
    }
    (catalog, player, ctx)
}

fn destination_of(analysis: &crate::Analysis, id: &str) -> (crate::inventory::Destination, String) {
    let found = analysis.inventory.iter().find(|s| s.item.id == id);
    let found = found.unwrap_or_else(|| panic!("{id} vanished"));
    (found.destination, found.reason.clone())
}

#[test]
fn spare_items_melt_from_a_up_unless_the_sale_pays_more() {
    use crate::inventory::Destination::{Melt, Sell};
    let spares = [
        ("a1", "giants-belt", "A", "epic"),
        ("b1", "giants-belt", "B", "epic"),
        ("rich", "negatron-cloak", "A", "epic"),
    ];
    let (catalog, mut player, ctx) = with_spares(json!({}), &spares);
    // An epic gives two essences; an attempt with an A costs 10,000 gold.
    for item in player.items.iter_mut().filter(|i| i.id == "rich") {
        item.sell_value = Some(20_002.0);
    }
    let analysis = analyse(&ctx, &catalog, &player);
    assert_eq!(destination_of(&analysis, "a1").0, Melt);
    assert_eq!(destination_of(&analysis, "b1").0, Sell);
    assert_eq!(destination_of(&analysis, "rich").0, Sell);
}

#[test]
fn only_gear_that_stays_is_refined_and_in_a_single_card() {
    use crate::ornn::CraftKind::Refine;
    let (catalog, mut player, ctx) = with_spares(json!({ "A": 9000 }), &[]);
    let ids: Vec<String> = player.worn("yone").map(|i| i.id.clone()).collect();
    for item in player.items.iter_mut().filter(|i| ids[..2].contains(&i.id)) {
        item.tier = "legendary".into();
        item.item_id = format!("infinity-edge-{}", item.id);
        item.band_born = Some(50);
        item.stats = Stats::from([("ad".into(), 80.0)]);
    }
    for item in player.items.iter_mut().filter(|i| i.id == ids[1]) {
        item.quality = "B".into();
    }
    let analysis = analyse(&ctx, &catalog, &player);
    let refining: Vec<_> = analysis
        .craft
        .options
        .iter()
        .filter(|o| o.kind == Refine)
        .collect();
    assert_eq!(refining.len(), 1);
    assert_eq!(
        (refining[0].items[0].id.as_str(), refining[0].to.as_str()),
        (ids[0].as_str(), "+4")
    );
    assert!(analysis.craft.passing.iter().any(|p| p.item.id == ids[1]));
}

#[test]
fn a_trio_is_only_worth_it_when_the_result_helps_someone() {
    use crate::inventory::Destination::Merge;
    // Six copies: each champion may end up wearing one.
    let trio =
        |id: &'static str| ["t1", "t2", "t3", "t4", "t5", "t6"].map(|copy| (copy, id, "A", "epic"));
    let (catalog, player, ctx) = with_spares(json!({ "A": 9000 }), &trio("giants-belt"));
    let useless = analyse(&ctx, &catalog, &player);
    let (destination, reason) = destination_of(&useless, "t1");
    assert_ne!(destination, Merge);
    assert!(reason.contains("Trio não compensa"), "{reason}");

    // The same copies, now an upgrade only one letter above.
    let (catalog, mut player, ctx) = with_spares(json!({ "A": 9000 }), &trio("noonquiver"));
    let worn_ids: Vec<String> = player.worn("yone").map(|i| i.id.clone()).collect();
    for item in &mut player.items {
        if item.item_id == "noonquiver" || worn_ids.contains(&item.id) && item.tier != "boots" {
            item.stats = Stats::from([("ad".into(), 60.0)]);
        }
    }
    let useful = analyse(&ctx, &catalog, &player);
    let option = useful
        .craft
        .options
        .iter()
        .find(|o| o.kind == crate::ornn::CraftKind::Merge);
    if let Some(option) = option.filter(|o| o.order.is_some()) {
        assert!((option.chance - 0.08).abs() < 1e-9);
        let tries = option.items.len() as i32 - 2;
        assert!((option.overall_chance - (1.0 - 0.92f64.powi(tries))).abs() < 1e-9);
        assert_eq!(destination_of(&useful, &option.items[0].id).0, Merge);
    } else {
        panic!("no useful trio: {:?}", option.map(|o| &o.blockers));
    }
}

#[test]
fn unknown_essence_and_locks_keep_items_safe() {
    use crate::inventory::Destination::Keep;
    let spares = [("a1", "giants-belt", "A", "epic")];
    let (catalog, mut player, ctx) = with_spares(json!({}), &spares);
    player
        .items
        .iter_mut()
        .filter(|i| i.id == "a1")
        .for_each(|i| i.locked = true);
    assert_eq!(
        destination_of(&analyse(&ctx, &catalog, &player), "a1").0,
        Keep
    );
    player.items.iter_mut().for_each(|i| i.locked = false);
    player.materials = None;
    let (destination, reason) = destination_of(&analyse(&ctx, &catalog, &player), "a1");
    assert_eq!(destination, Keep);
    assert!(reason.contains("essências"));
}

#[test]
fn one_spare_copy_is_kept_only_while_someone_could_wear_it() {
    use crate::inventory::Destination::Keep;
    let spares = [
        ("s1", "infinity-edge", "B", "legendary"),
        ("s2", "infinity-edge", "D", "legendary"),
    ];
    let (catalog, player, ctx) = with_spares(json!({ "A": 9000 }), &spares);
    let analysis = analyse(&ctx, &catalog, &player);
    let kept = ["s1", "s2"].map(|id| destination_of(&analysis, id).0 == Keep);
    assert!(!kept[1], "the weaker copy is never kept");
}

fn worn_item(id: &str, item: &str, equipped: bool) -> Value {
    json!({ "id": id, "itemId": item, "tier": "epic", "quality": "A", "equipped": equipped,
            "stats": { "ad": 10.0 }, "band": { "born": 1 } })
}

/// Seven full slots on both champions, as listed by the page load.
fn full_team(at: Millis) -> RawSnapshot {
    let worn: Vec<Value> = [
        "dagger",
        "long-sword",
        "pickaxe",
        "noonquiver",
        "giants-belt",
        "chain-vest",
        "boots",
    ]
    .iter()
    .map(|i| json!({ "id": format!("w-{i}"), "itemId": i, "quality": "A", "refine": 0 }))
    .collect();
    let mut page = raw(json!({ "champions": [
        { "id": "yone", "level": 30, "worn": [] }, { "id": "yasuo", "level": 30, "worn": worn }
    ] }));
    page.captured_at = at;
    page
}

fn focus_on_yone(at: Millis, bag: Vec<Value>) -> RawSnapshot {
    let mut claim = raw(json!({ "claim": {
        "team": [
            { "championId": "yone", "slot": 1, "level": 30, "focused": true, "hunting": true, "zoneId": "mid-lane" },
            { "championId": "yasuo", "slot": 2, "level": 30, "hunting": true, "zoneId": "mid-lane" }
        ],
        "character": { "championId": "yone", "level": 30, "inventory": bag }
    } }));
    claim.captured_at = at;
    claim
}

fn mentions_free_slot(ctx: &AdvisorContext, champion: &str) -> bool {
    LegendsIdle::default()
        .recommend(ctx)
        .unwrap()
        .iter()
        .filter(|r| r.champion_ids.iter().any(|c| c == champion))
        .flat_map(|r| &r.steps)
        .any(|s| s.instruction.contains("espaço livre"))
}

#[test]
fn a_full_champion_is_never_told_to_use_a_free_slot() {
    // The bag opened after the page load, with a new item in place of the dagger.
    let mut worn: Vec<Value> = [
        "long-sword",
        "pickaxe",
        "noonquiver",
        "giants-belt",
        "chain-vest",
        "boots",
    ]
    .iter()
    .map(|i| worn_item(&format!("w-{i}"), i, true))
    .collect();
    worn.push(worn_item("new", "negatron-cloak", true));
    let mut opened = raw(json!({ "gear": { "yasuo": { "worn": worn } } }));
    opened.captured_at = NOW - 2000;
    let bag = vec![
        worn_item("w-dagger", "dagger", false),
        worn_item("spare", "serrated-dirk", false),
    ];
    let ctx = context(&[
        full_team(NOW - 3000),
        opened,
        focus_on_yone(NOW - 1000, bag),
    ]);
    let (_, player) = load(&ctx);
    assert_eq!(player.worn("yasuo").count(), 7);
    assert!(player.knows_gear("yasuo"));
    assert!(player.worn("yasuo").any(|i| i.id == "new"));
    assert!(!mentions_free_slot(&ctx, "yasuo"));
}

#[test]
fn an_old_list_of_worn_items_silences_gear_advice_and_asks_to_open_the_bag() {
    // The dagger is back in the bag, so something else took its place and nobody said what.
    let bag = vec![
        worn_item("w-dagger", "dagger", false),
        worn_item("spare", "serrated-dirk", false),
    ];
    let ctx = context(&[full_team(NOW - 3000), focus_on_yone(NOW - 1000, bag)]);
    let (_, player) = load(&ctx);
    assert!(!player.knows_gear("yasuo"));
    assert!(player.knows_gear("yone"));
    assert!(!mentions_free_slot(&ctx, "yasuo"));
    let advice = LegendsIdle::default().recommend(&ctx).unwrap();
    let ask = advice.iter().find(|r| r.title.contains("Abra a mochila"));
    assert!(ask.unwrap().reason.contains("YASUO"));
}

#[test]
fn an_item_leaves_the_bag_when_a_newer_reading_no_longer_shows_it() {
    let ctx = context(&[
        focus_on_yone(NOW - 2000, vec![worn_item("sold", "dagger", false)]),
        focus_on_yone(NOW - 1000, vec![worn_item("kept", "pickaxe", false)]),
    ]);
    let mut moved = raw(json!({ "vault": { "items": [worn_item("kept", "pickaxe", false)] } }));
    moved.captured_at = NOW;
    let (_, player) = load(&ctx);
    assert_eq!(player.items.len(), 1);
    let mut all = ctx;
    let bank = LegendsIdle::default().validate_snapshot(&moved).unwrap();
    all.sections.extend(bank.sections);
    let (_, player) = load(&all);
    assert_eq!(player.items.len(), 1);
    assert_eq!(player.items[0].location, "bank");
}

#[test]
fn an_attribute_sheet_follows_what_changed_since_it_was_read() {
    use crate::model::{ChampionModel, Target};
    let sheet = |at: Millis, item: &str| {
        let mut s = raw(
            json!({ "me": { "character": { "championId": "yone", "level": 30,
            "stats": { "ad": 300.0, "baseAd": 180.0, "maxHp": 2000.0, "attackSpeed": 1.0 },
            "inventory": [worn_item(item, item, true)] } } }),
        );
        s.captured_at = at;
        s
    };
    let mut ctx = context(&[sheet(NOW - 1000, "dagger")]);
    let mut worn = raw(json!({ "gear": { "yone": { "worn": [] } } }));
    worn.captured_at = NOW;
    let later = LegendsIdle::default().validate_snapshot(&worn).unwrap();
    let ad = |ctx: &AdvisorContext| {
        let (catalog, player) = load(ctx);
        let model = ChampionModel::build(&catalog, &player, "yone", Target::default()).unwrap();
        assert!(!model.derived);
        model.base["ad"]
    };
    assert_eq!(ad(&ctx), 300.0);
    ctx.sections.extend(later.sections);
    // Ten attack damage, slightly less at level 30 because the item is from an old band.
    let after = ad(&ctx);
    assert!((290.0..290.5).contains(&after), "{after}");
}
