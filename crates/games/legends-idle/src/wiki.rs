//! Reads public facts from the Legends Idle wiki. Only facts and references are kept: no artwork
//! and no full page text.

use crate::catalog::*;
use crate::formulas::{is_scaled, screen_scale};
use idle_core::*;
use scraper::{ElementRef, Html, Selector};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const BASE: &str = "https://wiki.legendsidle.lol";

pub struct WikiProvider;

fn sel(css: &str) -> Selector {
    Selector::parse(css).expect("static selector")
}

fn text(el: ElementRef) -> String {
    el.text()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parses `1.250`, `1,84`, `13,2 mil`, `55%` (as 55) and `1.550 un/s`.
pub fn number(raw: &str) -> Option<f64> {
    let raw = raw.trim().replace('−', "-");
    let end = raw
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+')))
        .unwrap_or(raw.len());
    let (digits, suffix) = raw.split_at(end);
    let value: f64 = digits
        .trim_end_matches(['.', ','])
        .replace('.', "")
        .replace(',', ".")
        .parse()
        .ok()?;
    match suffix.trim_start() {
        s if s.starts_with("mil") && !s.starts_with("milh") => Some(value * 1e3),
        s if s.starts_with("mi") => Some(value * 1e6),
        _ => Some(value),
    }
}

/// Numbers separated by ` / `, as in ability ranks.
fn ranks(raw: &str) -> Vec<f64> {
    raw.split('/').filter_map(number).collect()
}

/// Low and high ends of `16,3 mil – 13 mil`; a single number is both ends.
fn span(raw: &str) -> Option<(f64, f64)> {
    let mut parts = raw.split('–').filter_map(number);
    let first = parts.next()?;
    Some((first, parts.next().unwrap_or(first)))
}

fn stat_key(label: &str, percent: bool) -> Option<&'static str> {
    Some(match (label, percent) {
        ("Dano de ataque", false) => "ad",
        ("Poder de habilidade", false) => "ap",
        ("Vida", false) => "hp",
        ("Mana", false) => "mana",
        ("Armadura", false) => "armor",
        ("Resistência mágica", false) => "mr",
        ("Velocidade de ataque", true) => "attackSpeed",
        ("Chance de crítico", true) => "critChance",
        ("Dano crítico", true) => "critDamage",
        ("Letalidade", false) => "lethality",
        ("Penetração de armadura", true) => "armorPenPct",
        ("Penetração mágica", false) => "magicPen",
        ("Penetração mágica", true) => "magicPenPct",
        ("Aceleração de habilidade", false) => "abilityHaste",
        ("Roubo de vida", true) => "lifeSteal",
        ("Vampirismo universal", true) => "omnivamp",
        ("Velocidade de movimento", false) => "moveSpeed",
        ("Velocidade de movimento", true) => "moveSpeedPct",
        ("Tenacidade", true) => "tenacity",
        _ => return None,
    })
}

/// Splits `Dano de ataque 92` into label, value and whether it is a percentage.
fn labelled_stat(raw: &str) -> Option<(String, f64, bool)> {
    let raw = raw.trim();
    let (label, value) = match raw.strip_suffix(" mil") {
        Some(head) => {
            let (label, v) = head.rsplit_once(' ')?;
            (label, number(v)? * 1e3)
        }
        None => {
            let (label, v) = raw.rsplit_once(' ')?;
            (label, number(v)?)
        }
    };
    let percent = raw.ends_with('%');
    Some((
        label.to_owned(),
        if percent { value / 100.0 } else { value },
        percent,
    ))
}

struct Table {
    head: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn tables(doc: &Html) -> Vec<Table> {
    let (row, cell) = (sel("tr"), sel("th, td"));
    doc.select(&sel("main table"))
        .map(|table| {
            let mut rows: Vec<Vec<String>> = table
                .select(&row)
                .map(|tr| tr.select(&cell).map(text).collect())
                .collect();
            let head = if rows.is_empty() {
                vec![]
            } else {
                rows.remove(0)
            };
            Table { head, rows }
        })
        .collect()
}

fn href_slug<'a>(el: ElementRef<'a>, prefix: &str) -> Option<&'a str> {
    let slug = el.value().attr("href")?.strip_prefix(prefix)?;
    let slug = slug.split(['#', '?']).next()?;
    (!slug.is_empty()).then_some(slug)
}

fn asset_id(el: ElementRef, folder: &str) -> Option<String> {
    let src = el.value().attr("src")?;
    Some(src.split(folder).nth(1)?.split(".png").next()?.to_owned())
}

// ---- items ----

fn parse_items(doc: &Html) -> Vec<ItemDefinition> {
    let (img, link, stat, family) = (
        sel("img[src*='/static/itens/']"),
        sel("a[href^='/itens/']"),
        sel(".at"),
        sel("a[href^='#familia-']"),
    );
    let band = sel("td[data-v]");
    let mut tier = "";
    let mut out = vec![];
    for el in doc.select(&sel("main h2[id], main tr[id^='item-']")) {
        if el.value().name() == "h2" {
            tier = match el.value().id() {
                Some("lendarios") => "legendary",
                Some("epicos") => "epic",
                Some("basicos") => "basic",
                Some("botas") => "boots",
                _ => "",
            };
            continue;
        }
        if tier.is_empty() {
            continue;
        }
        let (Some(id), Some(a)) = (
            el.select(&img).next().and_then(|i| asset_id(i, "/itens/")),
            el.select(&link).next(),
        ) else {
            continue;
        };
        let first_band = el
            .select(&band)
            .last()
            .and_then(|td| td.value().attr("data-v"))
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(1.0) as u32;
        let mut stats = Stats::new();
        let mut other_stats = vec![];
        for raw in el.select(&stat).map(text) {
            match labelled_stat(&raw).map(|(l, v, p)| (stat_key(&l, p), v)) {
                Some((Some(key), value)) => {
                    let unit = if is_scaled(key) {
                        screen_scale(first_band)
                    } else {
                        1.0
                    };
                    stats.insert(key.to_owned(), value / unit);
                }
                _ => other_stats.push(raw),
            }
        }
        out.push(ItemDefinition {
            id,
            slug: href_slug(a, "/itens/").unwrap_or_default().to_owned(),
            name: text(a),
            tier: tier.to_owned(),
            family: el.select(&family).next().map(text),
            first_band,
            stats,
            other_stats,
            special: vec![],
            zones: vec![],
        });
    }
    out
}

fn enrich_item(item: &mut ItemDefinition, doc: &Html, zone_ids: &HashMap<String, String>) {
    // The info box lists passives and actives by name under group headers.
    let (row, cell) = (sel("table.info tr"), sel("th, td"));
    let mut group = String::new();
    for tr in doc.select(&row) {
        let cells: Vec<String> = tr.select(&cell).map(text).collect();
        match cells.as_slice() {
            [only] => group = only.clone(),
            [name, _] if group.starts_with("Passiva") || group.starts_with("Ativo") => {
                item.special.push(name.clone());
            }
            _ => {}
        }
    }
    let zone_link = sel("tbody td:first-child a[href^='/zonas/']");
    let zones: BTreeSet<String> = doc
        .select(&sel("main table.por-zona"))
        .filter(|t| t.select(&sel("thead th")).next().map(text).as_deref() == Some("Zona"))
        .flat_map(|t| t.select(&zone_link).collect::<Vec<_>>())
        .filter_map(|a| zone_ids.get(href_slug(a, "/zonas/")?).cloned())
        .collect();
    item.zones = zones.into_iter().collect();
}

// ---- champions ----

fn growth_key(label: &str) -> Option<&'static str> {
    Some(match label {
        "Vida" => "hp",
        "Dano de ataque" => "ad",
        "Armadura" => "armor",
        "Resistência mágica" => "mr",
        "Velocidade de ataque" => "attackSpeed",
        "Dano crítico" => "critDamage",
        "Mana" => "mana",
        "Velocidade de movimento" => "moveSpeed",
        _ => return None,
    })
}

fn parse_damage(entry: ElementRef) -> Option<DamagePart> {
    let label = entry.select(&sel("dt")).next()?;
    let value = entry.select(&sel("dd")).next()?;
    let kinds: Vec<&str> = [
        (".fisico", "physical"),
        (".magico", "magic"),
        (".verdadeiro", "true"),
    ]
    .into_iter()
    .filter(|(css, _)| label.select(&sel(css)).next().is_some())
    .map(|(_, kind)| kind)
    .collect();
    let kind = *kinds.first()?;
    let mut part = DamagePart {
        kind: kind.to_owned(),
        ..Default::default()
    };
    if kinds.len() > 1 {
        part.unmodelled.push(text(label));
    }
    // The flat part is whatever precedes the first coloured `+ …` term.
    let whole = text(value);
    part.flat = ranks(whole.split('+').next().unwrap_or_default());
    for term in value.select(&sel(".ad, .ap, .extra")).map(text) {
        let body = term.trim_start_matches('+').trim();
        let split = body.rfind(['%']).map_or(0, |i| i + 1);
        let (numbers, unit) = body.split_at(split);
        let ratios: Vec<f64> = ranks(numbers).iter().map(|v| v / 100.0).collect();
        match unit.trim() {
            "AD" => part.ad = ratios,
            "AD bônus" => part.bonus_ad = ratios,
            "AP" => part.ap = ratios,
            _ => part.unmodelled.push(term),
        }
    }
    Some(part)
}

fn parse_champion(id: &str, doc: &Html) -> Option<Champion> {
    let name = text(doc.select(&sel("main h1")).next()?);
    let mut champion = Champion {
        id: id.to_owned(),
        name,
        ..Default::default()
    };
    for tr in doc.select(&sel("table.info tr")) {
        let cells: Vec<ElementRef> = tr.select(&sel("th, td")).collect();
        let [label, value] = cells.as_slice() else {
            continue;
        };
        match text(*label).as_str() {
            "Função" => champion.role = text(*value),
            "Famílias de item" => {
                champion.families = value.select(&sel("a")).map(text).collect();
            }
            _ => {}
        }
    }
    let table = doc.select(&sel("table.painel-niveis")).next()?;
    let levels: Vec<u32> = table
        .select(&sel("thead th.n"))
        .filter_map(|th| number(text(th).trim_start_matches("Nível ")))
        .map(|v| v as u32)
        .collect();
    for tr in table.select(&sel("tbody tr")) {
        let cells: Vec<String> = tr.select(&sel("td")).map(text).collect();
        let Some(key) = cells.first().and_then(|l| growth_key(l)) else {
            continue;
        };
        let points = levels
            .iter()
            .zip(&cells[1..])
            .filter_map(|(level, raw)| {
                let mut value = number(raw)?;
                if raw.ends_with('%') {
                    value /= 100.0;
                }
                if is_scaled(key) {
                    value /= screen_scale(*level);
                }
                Some((*level, value))
            })
            .collect();
        champion.growth.insert(key.to_owned(), points);
    }
    for section in doc.select(&sel("section.golpe")) {
        let Some(slot) = section
            .select(&sel("h3[id]"))
            .next()
            .and_then(|h| h.value().id())
        else {
            continue;
        };
        if !matches!(slot, "p" | "q" | "w" | "e" | "r") {
            continue;
        }
        let cooldown = section
            .select(&sel("dl.dados-golpe > div"))
            .find(|div| {
                div.select(&sel("dt"))
                    .next()
                    .is_some_and(|dt| text(dt) == "Recarga")
            })
            .and_then(|div| div.select(&sel("dd")).next())
            .map(|dd| ranks(&text(dd)))
            .unwrap_or_default();
        champion.abilities.push(Ability {
            slot: slot.to_owned(),
            cooldown,
            damage: section
                .select(&sel("dl.efeitos-golpe > div"))
                .filter_map(parse_damage)
                .collect(),
        });
    }
    Some(champion)
}

// ---- talent trees ----

fn parse_feat(raw: &str) -> Feat {
    let body = raw
        .trim_start_matches("Façanha:")
        .trim()
        .trim_end_matches('.');
    let target = body
        .split_whitespace()
        .filter_map(number)
        .next()
        .unwrap_or_default();
    let with = |prefix: &str| -> Option<String> {
        let (_, tail) = body.split_once(" com ")?;
        let tail = tail.split(',').next()?.trim();
        let source = match tail {
            "ataques básicos" => "attack",
            "a passiva" => "passive",
            "efeitos de itens" => "item",
            "Q" => "q",
            "W" => "w",
            "E" => "e",
            "R" => "r",
            _ => return None,
        };
        Some(format!("{prefix}:{source}"))
    };
    let metric = if body.starts_with("Abata três monstros de uma vez") {
        with("multi")
    } else if body.starts_with("Abata") && body.contains("chefes") {
        Some("boss".into())
    } else if body.starts_with("Abata") && body.contains(" com ") {
        with("kill")
    } else if body.starts_with("Abata") && body.ends_with("monstros") {
        Some("kill".into())
    } else if let Some(rest) = body.strip_prefix("Use ") {
        rest.split_whitespace()
            .next()
            .map(|skill| format!("cast:{}", skill.to_lowercase()))
    } else if body.starts_with("Prenda") {
        Some("hold".into())
    } else if body.starts_with("Ganhe em escudos") {
        Some("shield".into())
    } else if body.starts_with("Sofra") {
        Some("tank".into())
    } else {
        // Elites, crits, damage over time and healing: counter names were never observed.
        None
    };
    Feat {
        text: body.to_owned(),
        metric,
        target,
    }
}

/// `6 níveis, 6 pontos` or `2 níveis: 40 e 60 pontos`.
fn parse_costs(raw: &str) -> Option<Vec<u32>> {
    if let Some((_, list)) = raw.split_once(':') {
        let costs: Vec<u32> = list
            .split_whitespace()
            .filter_map(number)
            .map(|v| v as u32)
            .collect();
        return (!costs.is_empty()).then_some(costs);
    }
    let (levels, points) = raw.split_once(',')?;
    let levels = number(levels)? as u32;
    let points = number(points)? as u32;
    (levels > 0 && points.is_multiple_of(levels)).then(|| vec![points / levels; levels as usize])
}

fn parse_tree(champion: &str, doc: &Html, item_ids: &HashMap<String, String>) -> Option<Tree> {
    let mut tree = Tree {
        champion: champion.to_owned(),
        ..Default::default()
    };
    let to_item = |a: ElementRef| item_ids.get(href_slug(a, "/itens/")?).cloned();
    let item_link = sel("a[href^='/itens/']");
    let node_id = |id: &str| {
        id == "root"
            || (id.len() >= 2
                && id.starts_with(['x', 'y', 'z'])
                && id[1..].bytes().all(|b| b.is_ascii_digit()))
    };
    let (mut row, mut gate, mut kind) = (0, 0, NodeKind::Talent);
    for el in doc.select(&sel(
        "main .texto > h2[id], main .texto > p, main table.talentos th.grupo, main table.talentos tr[id]",
    )) {
        match el.value().name() {
            "h2" => match el.value().id() {
                Some("arvore" | "como-ler" | "raiz" | "combinacoes") | None => {}
                Some(_) => {
                    tree.paths.push(TalentPath {
                        name: text(el),
                        ..Default::default()
                    });
                }
            },
            "p" => {
                if let Some(path) = tree.paths.last_mut() {
                    let body = text(el);
                    if body.starts_with("Um conjunto que combina") {
                        path.items = el.select(&item_link).filter_map(to_item).collect();
                    } else if path.summary.is_empty() {
                        path.summary = body;
                    }
                }
            }
            "th" => {
                let head = text(el);
                row = number(&head)? as u32;
                gate = head
                    .split_once("abre com ")
                    .and_then(|(_, tail)| number(tail))
                    .unwrap_or(0.0) as u32;
                kind = if head.contains("Postura") {
                    NodeKind::Stance
                } else if head.contains("Técnica") {
                    NodeKind::Technique
                } else if head.contains("Ápice") {
                    NodeKind::Apex
                } else {
                    NodeKind::Talent
                };
            }
            _ => {
                let id = el.value().id().filter(|id| node_id(id))?;
                let small = el.select(&sel("small")).next()?;
                let skill = small.select(&sel(".de-que")).next().map(text)?;
                let costs = parse_costs(text(small).strip_prefix(&skill)?.trim())?;
                let is_root = id == "root";
                tree.nodes.push(TalentNode {
                    id: id.to_owned(),
                    name: text(el.select(&sel("b")).next()?),
                    skill,
                    path: (!is_root).then(|| tree.paths.len().saturating_sub(1)),
                    row: if is_root { 0 } else { row },
                    kind: if is_root { NodeKind::Talent } else { kind },
                    gate: if is_root { 0 } else { gate },
                    costs,
                    effects: el
                        .select(&sel("p:not(.facanha)"))
                        .map(text)
                        .collect(),
                    feat: el
                        .select(&sel("p.facanha"))
                        .next()
                        .map(|p| parse_feat(&text(p))),
                    synergies: el.select(&item_link).filter_map(to_item).collect(),
                });
            }
        }
    }
    for li in doc.select(&sel("main .texto > ul > li[id]")) {
        let nodes: Vec<String> = li
            .select(&sel("a[href^='#']"))
            .filter_map(|a| href_slug_anchor(a))
            .collect();
        if nodes.len() == 2 {
            tree.combos.push(TalentCombo {
                name: li
                    .select(&sel("strong"))
                    .next()
                    .map(text)
                    .unwrap_or_default(),
                nodes,
                text: text(li)
                    .split_once("): ")
                    .map(|(_, t)| t.to_owned())
                    .unwrap_or_default(),
            });
        }
    }
    (tree.paths.len() == 3 && tree.nodes.len() > 30).then_some(tree)
}

fn href_slug_anchor(a: ElementRef) -> Option<String> {
    Some(a.value().attr("href")?.strip_prefix('#')?.to_owned())
}

// ---- zones ----

fn parse_zone(slug: &str, doc: &Html, champion_ids: &BTreeSet<String>) -> Option<Zone> {
    let mut zone = Zone {
        slug: slug.to_owned(),
        name: text(doc.select(&sel("main h1")).next()?),
        ..Default::default()
    };
    // Red and blue lanes share artwork; the zone's own junk items carry its internal id.
    zone.id = doc
        .select(&sel("img[src*='/static/itens/junk-']"))
        .filter_map(|img| asset_id(img, "/itens/junk-"))
        .find_map(|name| {
            name.rsplit_once('-')
                .filter(|(_, n)| n.bytes().all(|b| b.is_ascii_digit()))
                .map(|(id, _)| id.to_owned())
        })
        .or_else(|| {
            // Some pages list the junk without images.
            doc.select(&sel("img[src*='/art/zona-']"))
                .next()
                .and_then(|img| asset_id(img, "/zona-"))
        })?;
    for tr in doc.select(&sel("table.info tr")) {
        let cells: Vec<String> = tr.select(&sel("th, td")).map(text).collect();
        let [label, value] = cells.as_slice() else {
            continue;
        };
        match label.as_str() {
            "Tipo" => zone.kind = value.clone(),
            "Níveis" => zone.levels = span(value).map(|(a, b)| (a as u32, b as u32))?,
            "Abre no nível" => zone.opens_at = number(value)? as u32,
            "Equipamento" => {
                let mut values = value.split_whitespace().skip(1).filter_map(number);
                zone.kills_per_item = values.next().map(|a| (a, values.next().unwrap_or(a)));
            }
            _ => {}
        }
    }
    let link = sel("a[href^='/campeoes/']");
    let mut boss = false;
    for el in doc.select(&sel("main .texto > h2[id], main .texto table.por-zona")) {
        if el.value().name() == "h2" {
            boss = el.value().id() == Some("chefe");
            continue;
        }
        let head: Vec<String> = el.select(&sel("thead th")).map(text).collect();
        match head
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice()
        {
            ["Monstro", "Nível", "Vida", ..] => {
                for tr in el.select(&sel("tbody tr")) {
                    let cells: Vec<String> = tr.select(&sel("td")).map(text).collect();
                    let [name, _, health, damage, armor, mr] = cells.as_slice() else {
                        if tr.select(&sel("th.grupo")).next().is_some() {
                            break; // summons pay nothing
                        }
                        continue;
                    };
                    zone.monsters.push(ZoneMonster {
                        name: name.trim_end_matches(" (elite)").to_owned(),
                        elite: name.ends_with("(elite)"),
                        boss,
                        health: span(health)?,
                        // Peaceful monsters show a dash.
                        damage: span(damage).unwrap_or_default(),
                        armor: number(armor)?,
                        magic_resistance: number(mr)?,
                    });
                }
            }
            ["Campeão", "Ritmo", ..] => {
                let mut end = 0;
                for tr in el.select(&sel("tbody tr")) {
                    if tr.select(&sel("th.grupo")).next().is_some() {
                        end += 1;
                        continue;
                    }
                    let Some(id) = tr
                        .select(&link)
                        .next()
                        .and_then(|a| href_slug(a, "/campeoes/"))
                        .filter(|id| champion_ids.contains(*id))
                    else {
                        continue;
                    };
                    let cells: Vec<String> = tr.select(&sel("td")).map(text).collect();
                    let (Some(xp), Some(gold)) = (
                        cells.get(2).and_then(|c| number(c)),
                        cells.get(3).and_then(|c| number(c)),
                    ) else {
                        continue;
                    };
                    let entry = zone.yields.entry(id.to_owned()).or_default();
                    if end <= 1 {
                        *entry = ZoneYield {
                            xp: (xp, xp),
                            gold: (gold, gold),
                        };
                    } else {
                        entry.xp.1 = xp;
                        entry.gold.1 = gold;
                    }
                }
            }
            _ => {}
        }
    }
    (zone.levels.1 > 0 && !zone.monsters.is_empty()).then_some(zone)
}

// ---- rules ----

fn parse_rules(
    craft: &Html,
    quality: &Html,
    damage: &Html,
    names: &HashMap<String, String>,
) -> CraftRules {
    let mut rules = CraftRules::default();
    let percent = |raw: &String| number(raw).map(|v| v / 100.0);
    for table in tables(quality) {
        if table.head.first().is_some_and(|h| h == "Letra")
            && table.head.get(1).is_some_and(|h| h == "Atributos")
        {
            rules.quality = table
                .rows
                .iter()
                .filter_map(|r| percent(r.get(1)?))
                .collect();
        }
    }
    for table in tables(craft) {
        let first = table.head.first().map(String::as_str).unwrap_or_default();
        let is_percent = table
            .rows
            .first()
            .and_then(|r| r.get(1))
            .is_some_and(|c| c.ends_with('%'));
        match first {
            "Para" if is_percent => {
                rules.refine_chance = table
                    .rows
                    .iter()
                    .map(|r| r[1..].iter().filter_map(percent).collect())
                    .collect();
            }
            "Para" => {
                rules.refine_pity = table
                    .rows
                    .iter()
                    .map(|r| {
                        r[1..]
                            .iter()
                            .filter_map(|c| number(c))
                            .map(|v| v as u32)
                            .collect()
                    })
                    .collect();
            }
            "Refino" => {
                rules.refine_gain = table
                    .rows
                    .iter()
                    .filter_map(|r| percent(r.get(1)?))
                    .collect();
            }
            "De" => {
                rules.merge_chance = table
                    .rows
                    .iter()
                    .filter_map(|r| percent(r.get(2)?))
                    .collect();
            }
            "Faixa nova" => {
                rules.raise_gold = table
                    .rows
                    .iter()
                    .filter_map(|r| {
                        let band = number(r.first()?.trim_start_matches("Faixa "))? as u32;
                        Some((band, r[1..].iter().filter_map(|c| number(c)).collect()))
                    })
                    .collect();
            }
            "Letra" => {
                if let Some(gold) = table
                    .rows
                    .iter()
                    .find(|r| r.first().is_some_and(|c| c == "Ouro"))
                {
                    rules.refine_gold = gold[1..].iter().filter_map(|c| number(c)).collect();
                }
            }
            _ => {}
        }
    }
    for table in tables(damage) {
        if table.head.get(1).is_some_and(|h| h == "Habilidades") {
            for row in &table.rows {
                if let (Some(id), Some(ability), Some(attack), Some(item)) = (
                    row.first().and_then(|n| names.get(n)),
                    row.get(1).and_then(|c| number(c)),
                    row.get(2).and_then(|c| number(c)),
                    row.get(3).and_then(|c| number(c)),
                ) {
                    rules.class_factors.insert(
                        id.clone(),
                        ClassFactors {
                            ability,
                            attack,
                            item,
                        },
                    );
                }
            }
        }
    }
    rules
}

// ---- provider ----

fn entity<T: Serialize>(
    kind: &str,
    id: &str,
    name: &str,
    path: &str,
    search_text: String,
    data: &T,
) -> KnowledgeEntity {
    KnowledgeEntity {
        kind: kind.to_owned(),
        id: id.to_owned(),
        name: name.to_owned(),
        url: format!("{BASE}{path}"),
        search_text,
        data: serde_json::to_value(data).unwrap_or_default(),
    }
}

impl KnowledgeProvider for WikiProvider {
    fn host(&self) -> &str {
        "wiki.legendsidle.lol"
    }

    fn sitemap_url(&self) -> &str {
        "https://wiki.legendsidle.lol/sitemap.xml"
    }

    fn wants(&self, path: &str) -> bool {
        path == "/itens"
            || [
                "/itens/",
                "/campeoes/",
                "/arvores/",
                "/zonas/",
                "/monstros/",
                "/sistemas/",
                "/formulas/",
            ]
            .iter()
            .any(|prefix| path.starts_with(prefix))
    }

    fn picture_url(&self, kind: &str, name: &str) -> Option<String> {
        let folder = match kind {
            "champion" => "",
            "item" => "itens/",
            "skill" => "skills/",
            "stat" => "stats/",
            "material" => "craft/",
            "zone" => "art/zona-",
            "monster" => "art/monster-",
            _ => return None,
        };
        Some(format!("{BASE}/static/{folder}{name}.png"))
    }

    fn build(&self, pages: &[SourcePage]) -> Result<KnowledgeBuild, GameError> {
        let page = |path: &str| {
            pages
                .iter()
                .find(|p| p.url.strip_prefix(BASE) == Some(path))
                .map(|p| Html::parse_document(&p.body))
                .ok_or_else(|| GameError::Knowledge(format!("página ausente: {path}")))
        };
        let under = |prefix: &'static str| {
            pages.iter().filter_map(move |p| {
                let slug = p.url.strip_prefix(BASE)?.strip_prefix(prefix)?;
                Some((slug, p))
            })
        };
        let mut kinds: BTreeMap<String, KindCoverage> = BTreeMap::new();
        let mut errors = vec![];
        let mut entities = vec![];

        // Champions
        let mut champions = vec![];
        for (slug, p) in under("/campeoes/") {
            let entry = kinds.entry("champion".into()).or_default();
            entry.found += 1;
            match parse_champion(slug, &Html::parse_document(&p.body)) {
                Some(c) => champions.push(c),
                None => errors.push(format!("campeão não reconhecido: {slug}")),
            }
        }
        let champion_ids: BTreeSet<String> = champions.iter().map(|c| c.id.clone()).collect();
        let champion_names: HashMap<String, String> = champions
            .iter()
            .map(|c| (c.name.clone(), c.id.clone()))
            .collect();

        // Zones
        let mut zones = vec![];
        for (slug, p) in under("/zonas/") {
            let entry = kinds.entry("zone".into()).or_default();
            entry.found += 1;
            match parse_zone(slug, &Html::parse_document(&p.body), &champion_ids) {
                Some(z) => zones.push(z),
                None => errors.push(format!("zona não reconhecida: {slug}")),
            }
        }
        let zone_ids: HashMap<String, String> = zones
            .iter()
            .map(|z| (z.slug.clone(), z.id.clone()))
            .collect();

        // Items
        let mut items = parse_items(&page("/itens")?);
        let item_ids: HashMap<String, String> = items
            .iter()
            .map(|i| (i.slug.clone(), i.id.clone()))
            .collect();
        for item in &mut items {
            match pages
                .iter()
                .find(|p| p.url.strip_prefix(BASE) == Some(&format!("/itens/{}", item.slug)))
            {
                Some(p) => enrich_item(item, &Html::parse_document(&p.body), &zone_ids),
                None => errors.push(format!("página do item ausente: {}", item.slug)),
            }
        }

        // Trees
        let mut trees = vec![];
        for (slug, p) in under("/arvores/") {
            let entry = kinds.entry("tree".into()).or_default();
            entry.found += 1;
            match parse_tree(slug, &Html::parse_document(&p.body), &item_ids) {
                Some(t) => trees.push(t),
                None => errors.push(format!("árvore não reconhecida: {slug}")),
            }
        }

        let rules = parse_rules(
            &page("/sistemas/craft")?,
            &page("/sistemas/qualidade")?,
            &page("/formulas/dano")?,
            &champion_names,
        );
        rules.validate().map_err(GameError::Knowledge)?;

        // A mostly unreadable source means its layout changed: keep the previous version.
        for (label, ok, found) in [
            ("campeões", champions.len(), kinds.get("champion")),
            ("zonas", zones.len(), kinds.get("zone")),
            ("árvores", trees.len(), kinds.get("tree")),
        ] {
            let found = found.map_or(0, |k| k.found) as usize;
            if found == 0 || ok * 10 < found * 8 {
                return Err(GameError::Knowledge(format!(
                    "a wiki mudou de formato: só {ok} de {found} {label} foram lidos"
                )));
            }
        }
        if items.len() < 50 {
            return Err(GameError::Knowledge(
                "a lista de itens mudou de formato".into(),
            ));
        }

        for c in &champions {
            let entry = kinds.entry("champion".into()).or_default();
            entry.imported += 1;
            let modelled = c.abilities.iter().any(|a| {
                a.damage
                    .iter()
                    .any(|d| !d.flat.is_empty() || !d.ad.is_empty())
            });
            entry.math += u32::from(modelled && c.growth.contains_key("ad"));
            entities.push(entity(
                "champion",
                &c.id,
                &c.name,
                &format!("/campeoes/{}", c.id),
                format!("{} {}", c.role, c.families.join(" ")),
                c,
            ));
        }
        for t in &trees {
            let entry = kinds.entry("tree".into()).or_default();
            entry.imported += 1;
            entry.math += 1;
            let name = champions
                .iter()
                .find(|c| c.id == t.champion)
                .map_or(t.champion.as_str(), |c| c.name.as_str());
            let body = t
                .nodes
                .iter()
                .map(|n| n.name.as_str())
                .chain(t.paths.iter().map(|p| p.name.as_str()))
                .collect::<Vec<_>>()
                .join(", ");
            entities.push(entity(
                "tree",
                &t.champion,
                &format!("Árvore de {name}"),
                &format!("/arvores/{}", t.champion),
                body,
                t,
            ));
        }
        let entry = kinds.entry("item".into()).or_default();
        entry.found = items.len() as u32;
        for i in &items {
            entry.imported += 1;
            // Special effects are not simulated, so those items count as text only.
            entry.math += u32::from(i.special.is_empty() && i.other_stats.is_empty());
            for other in &i.other_stats {
                let label = other
                    .rsplit_once(' ')
                    .map_or(other.as_str(), |(l, _)| l)
                    .to_owned();
                if !entry.missing_fields.contains(&label) {
                    entry.missing_fields.push(label);
                }
            }
            entities.push(entity(
                "item",
                &i.id,
                &i.name,
                &format!("/itens/{}", i.slug),
                format!(
                    "{} {} {}",
                    i.tier,
                    i.family.as_deref().unwrap_or_default(),
                    i.special.join(" ")
                ),
                i,
            ));
        }
        for z in &zones {
            let entry = kinds.entry("zone".into()).or_default();
            entry.imported += 1;
            entry.math += u32::from(!z.yields.is_empty());
            let monsters: Vec<&str> = z.monsters.iter().map(|m| m.name.as_str()).collect();
            entities.push(entity(
                "zone",
                &z.id,
                &z.name,
                &format!("/zonas/{}", z.slug),
                format!(
                    "{} níveis {}–{} {}",
                    z.kind,
                    z.levels.0,
                    z.levels.1,
                    monsters.join(" ")
                ),
                z,
            ));
        }
        // Reference-only pages: indexed by title and headings, never copied.
        for (kind, prefix) in [
            ("monster", "/monstros/"),
            ("system", "/sistemas/"),
            ("formula", "/formulas/"),
        ] {
            for (slug, p) in under(prefix) {
                let doc = Html::parse_document(&p.body);
                let Some(title) = doc.select(&sel("main h1")).next().map(text) else {
                    errors.push(format!("página sem título: {prefix}{slug}"));
                    continue;
                };
                let headings: Vec<String> =
                    doc.select(&sel("main h2, main h3")).map(text).collect();
                let entry = kinds.entry(kind.into()).or_default();
                entry.found += 1;
                entry.imported += 1;
                entities.push(entity(
                    kind,
                    slug,
                    &title,
                    &format!("{prefix}{slug}"),
                    headings.join(", "),
                    &headings,
                ));
            }
        }
        entities.push(entity(
            "rules",
            "craft",
            "Regras de craft e dano",
            "/sistemas/craft",
            "refinar juntar derreter faixa chance ouro essência".into(),
            &rules,
        ));
        Ok(KnowledgeBuild {
            entities,
            coverage: KnowledgeCoverage { kinds, errors },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localized_numbers() {
        assert_eq!(number("1.250"), Some(1250.0));
        assert_eq!(number("1,84"), Some(1.84));
        assert_eq!(number("13,2 mil"), Some(13200.0));
        assert_eq!(number("1,5 milhão"), Some(1.5e6));
        assert_eq!(number("0,5%"), Some(0.5));
        assert_eq!(number("−30"), Some(-30.0));
        assert_eq!(number("—"), None);
        assert_eq!(span("16,3 mil – 13 mil"), Some((16300.0, 13000.0)));
    }

    #[test]
    fn costs_and_feats() {
        assert_eq!(parse_costs("3 níveis, 12 pontos"), Some(vec![4, 4, 4]));
        assert_eq!(parse_costs("2 níveis: 40 e 60 pontos"), Some(vec![40, 60]));
        assert_eq!(parse_costs("texto novo"), None);
        let feat = parse_feat("Façanha: Abata 3.000 monstros com Q.");
        assert_eq!(
            (feat.metric.as_deref(), feat.target),
            (Some("kill:q"), 3000.0)
        );
        let feat = parse_feat("Façanha: Use W 75.000 vezes.");
        assert_eq!(
            (feat.metric.as_deref(), feat.target),
            (Some("cast:w"), 75000.0)
        );
        assert_eq!(parse_feat("Façanha: Dê 900 acertos críticos.").metric, None);
    }

    #[test]
    fn items_are_read_in_champion_units() {
        // Synthetic markup following the wiki's structure.
        let html = Html::parse_document(
            r##"<main><h2 id="lendarios">Lendários</h2><table><tr id="item-x">
            <td><img src="/static/itens/fake-blade.png"><a href="/itens/lamina-falsa">Lâmina Falsa</a></td>
            <td><span class="at">Dano de ataque 92</span><span class="at">Chance de crítico 25%</span>
            <span class="at">Força adaptativa 9</span></td>
            <td><a href="#familia-crit">Crítico</a></td><td data-v="100">100</td></tr></table></main>"##,
        );
        let items = parse_items(&html);
        assert_eq!(items[0].id, "fake-blade");
        assert_eq!(items[0].first_band, 100);
        assert!((items[0].stats["ad"] - 50.0).abs() < 0.3);
        assert_eq!(items[0].stats["critChance"], 0.25);
        assert_eq!(items[0].other_stats, ["Força adaptativa 9"]);
    }

    /// Runs against pages saved on this machine; wiki content is never committed.
    /// `IDLE_WIKI_PAGES=<dir> cargo test -p game-legends-idle real_wiki -- --nocapture`
    #[test]
    fn real_wiki_pages_when_available() {
        let Some(dir) = std::env::var_os("IDLE_WIKI_PAGES") else {
            return;
        };
        let pages: Vec<SourcePage> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|f| SourcePage {
                url: format!(
                    "{BASE}/{}",
                    f.file_name()
                        .to_string_lossy()
                        .trim_end_matches(".html")
                        .replace('_', "/")
                ),
                body: std::fs::read_to_string(f.path()).unwrap(),
            })
            .collect();
        let build = WikiProvider.build(&pages).unwrap();
        println!("{:#?}", build.coverage);
        for kind in ["champion", "zone", "item"] {
            if let Some(e) = build.entities.iter().find(|e| {
                e.kind == kind && ["yone", "mid-lane", "trinity-force"].contains(&e.id.as_str())
            }) {
                println!("{} {}", e.id, e.data);
            }
        }
        let tree = build.entities.iter().find(|e| e.kind == "tree").unwrap();
        println!("{}", tree.data["nodes"][8]);
    }
}
