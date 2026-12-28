//! Turns advisor results into the shared recommendation contract, in PT-BR.

use crate::catalog::*;
use crate::formulas::*;
use crate::gear::GearPlan;
use crate::hunt::{HuntPlan, MIN_ZONE_GAIN, ZoneFit};
use crate::inventory::{Destination, SortedItem};
use crate::ornn::{CraftKind, CraftPlan};
use crate::state::Player;
use crate::talents::{Blocker, TalentPlan};
use crate::wiki::BASE;
use crate::{GAME_ID, RULESET};
use idle_core::*;

const STALE_AFTER_MS: Millis = 24 * 3_600_000;
/// Below this, live fields are treated as current.
const LIVE_WINDOW_MS: Millis = 3 * 60_000;

pub struct Advice<'a> {
    pub context: &'a AdvisorContext,
    pub catalog: &'a Catalog,
    pub player: &'a Player,
    pub gear: &'a [GearPlan],
    pub talents: &'a [TalentPlan],
    pub craft: &'a CraftPlan,
    pub hunts: &'a [HuntPlan],
    pub inventory: &'a [SortedItem],
}

pub fn thousands(value: f64) -> String {
    let digits = format!("{:.0}", value.abs());
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if value < 0.0 { format!("-{out}") } else { out }
}

fn percent(value: f64) -> String {
    format!("{:+.1}%", value * 100.0).replace('.', ",")
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// "A, B e C".
pub fn listing<T: AsRef<str>>(names: &[T]) -> String {
    let names: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} e {last}", rest.join(", ")),
        Some((last, _)) => (*last).to_owned(),
        None => String::new(),
    }
}

fn objective_label(id: &str) -> &'static str {
    crate::OBJECTIVES
        .iter()
        .find(|(key, _)| *key == id)
        .map_or("Balanceado", |(_, label)| label)
}

impl Advice<'_> {
    fn base(
        &self,
        category: Category,
        priority: Priority,
        key: &[&str],
        champion: Option<&str>,
        title: String,
        sections: &[&str],
    ) -> Recommendation {
        let category_key = format!("{category:?}");
        let mut parts = vec![self.context.profile_id.as_str(), &category_key];
        parts.extend(champion);
        parts.extend(key);
        let objective = champion.map_or(self.context.goals.objective.as_str(), |c| {
            self.context.goals.objective_for(c)
        });
        Recommendation {
            id: stable_id(&parts),
            game_id: GAME_ID.into(),
            profile_id: self.context.profile_id.clone(),
            champion_ids: champion.map(str::to_owned).into_iter().collect(),
            category,
            priority,
            title,
            reason: String::new(),
            steps: vec![],
            objective: objective_label(objective).into(),
            costs: vec![],
            effects: vec![],
            risks: vec![],
            blockers: vec![],
            confidence: Confidence::Medium,
            sources: vec![],
            snapshot_id: self.context.snapshot_id.clone(),
            rule_version: format!("{RULESET}+{}", self.catalog.version),
            data_observed_at: self.player.seen_at(sections),
            generated_at: self.context.now,
        }
    }

    fn source(&self, path: &str, anchor: Option<&str>) -> SourceRef {
        SourceRef {
            url: format!("{BASE}{path}"),
            anchor: anchor.map(str::to_owned),
            knowledge_version: self.catalog.version.clone(),
        }
    }

    pub fn all(&self) -> Vec<Recommendation> {
        let mut out = vec![];
        self.team(&mut out);
        self.reading(&mut out);
        self.gear(&mut out);
        self.talents(&mut out);
        self.craft(&mut out);
        self.hunts(&mut out);
        self.melt(&mut out);
        self.inventory(&mut out);
        self.goals(&mut out);
        for rec in &mut out {
            let age = self.context.now - rec.data_observed_at;
            if age > STALE_AFTER_MS {
                rec.confidence = rec.confidence.min(Confidence::Low);
                rec.risks
                    .push("Os dados têm mais de um dia: abra o jogo para atualizar.".into());
            }
        }
        out
    }

    // ---- champion status: only observed facts ----

    fn team(&self, out: &mut Vec<Recommendation>) {
        let live = self.context.now - self.player.seen_at(&["team"]) <= LIVE_WINDOW_MS;
        for member in &self.player.team {
            let name = self.catalog.champion_name(&member.champion_id);
            if !member.hunting {
                let mut rec = self.base(
                    Category::Hunt,
                    if live {
                        Priority::Critical
                    } else {
                        Priority::High
                    },
                    &["idle"],
                    Some(&member.champion_id),
                    format!("{name} está parado"),
                    &["team"],
                );
                rec.reason = match &member.ended {
                    Some(why) => {
                        format!("A última caçada terminou (motivo informado pelo jogo: {why}).")
                    }
                    None => "O campeão está no time, mas não está caçando.".into(),
                };
                let zone = member
                    .last_zone
                    .as_deref()
                    .map_or("a melhor zona aberta", |z| self.catalog.zone_name(z));
                let mut step = Step::new(format!("No jogo, mande {name} para {zone}."));
                if let Some(id) = &member.last_zone {
                    step = step.entity(format!("zone/{id}"));
                }
                rec.steps = vec![step];
                rec.effects = vec![Effect {
                    metric: "Caçando".into(),
                    before: Some(0.0),
                    after: Some(1.0),
                    unit: "campeão".into(),
                    evidence: Evidence::Observed,
                }];
                rec.confidence = if live {
                    Confidence::High
                } else {
                    Confidence::Low
                };
                rec.sources = vec![self.source("/sistemas/time", None)];
                out.push(rec);
            }
        }
        let account = &self.player.account;
        if let Some(slots) = account.open_slots
            && !self.player.team.is_empty()
            && slots as usize > self.player.team.len()
        {
            let free = slots as usize - self.player.team.len();
            let mut rec = self.base(
                Category::Progression,
                Priority::High,
                &["slots"],
                None,
                format!(
                    "Você tem {} no time",
                    plural(free, "vaga livre", "vagas livres")
                ),
                &["slots", "team"],
            );
            rec.reason =
                "Cada campeão a mais caça em paralelo, com a mesma bolsa e o mesmo ouro.".into();
            rec.steps = vec![Step::new(
                "Na Ficha (C), aba Campeões, ponha mais um campeão no time e escolha a caçada.",
            )];
            rec.confidence = Confidence::High;
            rec.sources = vec![self.source("/sistemas/time", Some("vagas"))];
            out.push(rec);
        }
        if let (Some(used), Some(size)) = (account.bag_used, account.bag_size)
            && size > 0
            && used * 10 >= size * 9
        {
            let mut rec = self.base(
                Category::Inventory,
                if used >= size {
                    Priority::Critical
                } else {
                    Priority::High
                },
                &["bag"],
                None,
                format!("Mochila quase cheia: {used} de {size}"),
                &["account"],
            );
            rec.reason = "Com a mochila cheia, o item que cair vira ouro na hora.".into();
            rec.steps = vec![Step::new(
                "Abra o Inventário e siga os destinos sugeridos para liberar espaço.",
            )];
            rec.confidence = Confidence::High;
            rec.sources = vec![self.source("/sistemas/mochila-e-banco", None)];
            out.push(rec);
        }
    }

    /// Asks for the one thing the app cannot do alone: open the bag so the game shows everything.
    fn reading(&self, out: &mut Vec<Recommendation>) {
        let old: Vec<&str> = self
            .gear
            .iter()
            .filter(|p| !self.player.knows_gear(&p.champion_id))
            .map(|p| self.catalog.champion_name(&p.champion_id))
            .collect();
        let materials = self.player.materials.is_none() && self.player.account.gold.is_some();
        if old.is_empty() && !materials {
            return;
        }
        let mut rec = self.base(
            Category::Inventory,
            Priority::High,
            &["read"],
            None,
            "Abra a mochila no jogo (tecla I)".into(),
            &["team"],
        );
        rec.reason = if old.is_empty() {
            "Falta ler o baú e as essências.".into()
        } else {
            format!(
                "Os itens de {} mudaram desde a última leitura. Até lá, o app não sugere trocas para não errar.",
                listing(&old)
            )
        };
        rec.steps = vec![Step::new(
            "Aperte I no jogo e espere uns segundos. O app lê baú, essências, itens e talentos do time sozinho.",
        )];
        rec.confidence = Confidence::High;
        rec.sources = vec![self.source("/sistemas/mochila-e-banco", None)];
        out.push(rec);
    }

    fn gear(&self, out: &mut Vec<Recommendation>) {
        for plan in self.gear.iter().filter(|p| !p.swaps.is_empty()) {
            let name = self.catalog.champion_name(&plan.champion_id);
            let worn = format!("worn:{}", plan.champion_id);
            let sections = ["inventory", worn.as_str()];
            let ids: Vec<&str> = plan.swaps.iter().map(|s| s.add.id.as_str()).collect();
            let gain: f64 = plan.swaps.iter().map(|s| s.gain).sum();
            let mut rec = self.base(
                Category::Gear,
                if gain >= 0.10 {
                    Priority::High
                } else {
                    Priority::Medium
                },
                &ids,
                Some(&plan.champion_id),
                format!(
                    "Equipe {} em {name}",
                    plural(plan.swaps.len(), "item melhor", "itens melhores")
                ),
                &sections,
            );
            rec.reason = format!(
                "São itens que você já tem. Para o objetivo {}, o conjunto muda o dano em {} e a resistência em {} (estimativa).",
                rec.objective,
                percent(plan.damage_change),
                percent(plan.endurance_change)
            );
            for swap in &plan.swaps {
                let mut step = Step::new(match &swap.remove {
                    Some(old) => {
                        format!("Equipe {} no lugar de {}.", swap.add.label(), old.label())
                    }
                    None => format!("Equipe {} no espaço livre.", swap.add.label()),
                })
                .entity(&swap.add.id);
                if let Some(old) = &swap.remove {
                    step = step.entity(&old.id);
                }
                if let Some(owner) = &swap.taken_from {
                    step.prerequisites.push(format!(
                        "Tire o item de {}, que está fora do time.",
                        self.catalog.champion_name(owner)
                    ));
                }
                if swap.add.location == "bank" {
                    step.prerequisites
                        .push("Retire o item do baú, na Fonte.".into());
                }
                rec.steps.push(step);
            }
            rec.effects = vec![
                Effect {
                    metric: "Dano por segundo".into(),
                    before: Some(100.0),
                    after: Some(100.0 * (1.0 + plan.damage_change)),
                    unit: "% do atual".into(),
                    evidence: Evidence::Estimated,
                },
                Effect {
                    metric: "Resistência a dano".into(),
                    before: Some(100.0),
                    after: Some(100.0 * (1.0 + plan.endurance_change)),
                    unit: "% da atual".into(),
                    evidence: Evidence::Estimated,
                },
            ];
            let unknown: Vec<String> = plan
                .swaps
                .iter()
                .flat_map(|s| s.unevaluated.clone())
                .collect();
            if !unknown.is_empty() {
                rec.risks
                    .push(format!("Efeitos fora da conta: {}.", unknown.join("; ")));
            }
            if plan.derived_stats {
                rec.risks.push(format!(
                    "Atributos de {name} calculados pela wiki, sem os talentos: o jogo só mostra a ficha do campeão em foco."
                ));
            }
            rec.confidence = match (plan.derived_stats, plan.calibrated, unknown.is_empty()) {
                (false, true, true) => Confidence::High,
                (false, _, _) => Confidence::Medium,
                _ => Confidence::Low,
            };
            rec.sources = vec![
                self.source("/formulas/dano", None),
                self.source("/sistemas/qualidade", Some("letras")),
            ];
            out.push(rec);
        }
    }

    fn talents(&self, out: &mut Vec<Recommendation>) {
        for plan in self.talents.iter().filter(|p| p.free > 0) {
            let now: Vec<_> = plan.steps.iter().filter(|s| s.affordable_now).collect();
            if now.is_empty() {
                continue;
            }
            let name = self.catalog.champion_name(&plan.champion_id);
            let keys: Vec<String> = now
                .iter()
                .map(|s| format!("{}{}", s.node_id, s.to_rank))
                .collect();
            let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
            let section = format!("tree:{}", plan.champion_id);
            let mut rec = self.base(
                Category::Talent,
                Priority::High,
                &key_refs,
                Some(&plan.champion_id),
                format!(
                    "Gaste {} de {name}",
                    plural(plan.free as usize, "ponto de talento", "pontos de talento")
                ),
                &[&section],
            );
            let detour = now
                .iter()
                .find_map(|s| s.path.as_ref().filter(|p| **p != plan.path));
            rec.reason = match detour {
                None => format!("Avança no caminho {}, o principal de {name}.", plan.path),
                Some(other) => format!(
                    "Um ponto em {other} rende mais agora. O caminho principal continua sendo {}.",
                    plan.path
                ),
            };
            rec.steps = now
                .iter()
                .map(|s| {
                    Step::new(format!(
                        "{}: do nível {} ao {} ({}).",
                        s.name,
                        s.from_rank,
                        s.to_rank,
                        plural(s.cost as usize, "ponto", "pontos")
                    ))
                    .entity(&s.node_id)
                    .entity(self.catalog.skill_picture(&plan.champion_id, &s.node_id))
                })
                .collect();
            let gain: f64 = now.iter().filter_map(|s| s.gain).sum();
            rec.effects = vec![Effect {
                metric: format!("Ganho para {}", rec.objective),
                before: Some(0.0),
                after: (gain > 0.0).then_some(gain * 100.0),
                unit: "%".into(),
                evidence: if gain > 0.0 {
                    Evidence::Estimated
                } else {
                    Evidence::Unknown
                },
            }];
            rec.risks
                .push("A ordem é uma heurística, não um ótimo comprovado.".into());
            if now.iter().any(|s| s.gain.is_none()) {
                rec.risks
                    .push("Parte dos efeitos é condicional e não entra na conta.".into());
            }
            rec.risks.push(
                "Pontos confirmados só voltam redistribuindo a árvore inteira, por 500.000 de ouro na primeira vez e o dobro a cada nova.".into(),
            );
            rec.confidence = Confidence::Medium;
            rec.sources = vec![
                self.source(&format!("/arvores/{}", plan.champion_id), None),
                self.source("/sistemas/arvores", None),
            ];
            out.push(rec);
        }
        // Feats worth chasing: only when the gate is already open.
        for plan in self.talents {
            let next = plan.blocked.iter().find_map(|b| match &b.blocker {
                Blocker::Feat {
                    text,
                    target,
                    progress: Some(p),
                } => Some((b, text, *target, *p)),
                _ => None,
            });
            let Some((node, text, target, progress)) = next else {
                continue;
            };
            let section = format!("tree:{}", plan.champion_id);
            let mut rec = self.base(
                Category::Progression,
                Priority::Low,
                &["feat", &node.node_id],
                Some(&plan.champion_id),
                format!(
                    "Façanha de {} libera {}",
                    self.catalog.champion_name(&plan.champion_id),
                    node.name
                ),
                &[&section],
            );
            rec.reason = format!(
                "{text}. Já fez {} de {}.",
                thousands(progress),
                thousands(target)
            );
            rec.steps = vec![
                Step::new("Continue caçando: a contagem anda com o jogo aberto ou fechado.")
                    .entity(&node.node_id),
            ];
            rec.effects = vec![Effect {
                metric: "Façanha".into(),
                before: Some(progress),
                after: Some(target),
                unit: "".into(),
                evidence: Evidence::Observed,
            }];
            rec.confidence = Confidence::High;
            rec.sources = vec![self.source(
                &format!("/arvores/{}", plan.champion_id),
                Some(&node.node_id),
            )];
            out.push(rec);
        }
    }

    fn craft(&self, out: &mut Vec<Recommendation>) {
        for option in &self.craft.options {
            // Blocked refines are listed in the Ornn screen; one summary is enough here.
            let Some(order) = option.order else { continue };
            let item = &option.items[0];
            let champion = option.champion_id.as_deref();
            let (title, instruction) = match option.kind {
                CraftKind::Merge if option.chance < 1.0 => (
                    format!(
                        "Arrisque {} {} {} no trio do Ornn",
                        option.items.len(),
                        item.name,
                        option.from
                    ),
                    format!(
                        "No Ornn, aba Juntar, tente com {} {} até sair um {} ou sobrarem 2 cópias.",
                        item.name, option.from, option.to
                    ),
                ),
                CraftKind::Merge => (
                    format!("Junte 3 {} {}", item.name, option.from),
                    format!(
                        "No Ornn, aba Juntar, use as três cópias de {} {}.",
                        item.name, option.from
                    ),
                ),
                CraftKind::Refine => continue, // one card for all of them, below
                CraftKind::Raise => (
                    format!("Suba {} para a {}", item.name, option.to),
                    format!(
                        "No Ornn, aba Subir de faixa, leve o item para a {}.",
                        option.to
                    ),
                ),
            };
            let ids: Vec<&str> = option.items.iter().map(|i| i.id.as_str()).collect();
            let mut key = vec![option.to.as_str()];
            key.extend(ids.iter().copied());
            let mut rec = self.base(
                Category::Craft,
                if option.kind == CraftKind::Merge {
                    Priority::Low
                } else {
                    Priority::Medium
                },
                &key,
                champion,
                title,
                &["inventory", "account"],
            );
            rec.reason = match (option.kind, option.gain) {
                (CraftKind::Merge, gain) => format!(
                    "{:.0}% de chance por tentativa e {:.0}% no total. Um {} seria cerca de {} para {}, sem gastar ouro.",
                    option.chance * 100.0,
                    option.overall_chance * 100.0,
                    option.to,
                    percent(gain.unwrap_or(0.0)),
                    champion.map_or("o time", |c| self.catalog.champion_name(c)),
                ),
                (_, Some(gain)) => format!(
                    "Cerca de {} para {} por {} de ouro em média.",
                    percent(gain),
                    champion.map_or("o campeão", |c| self.catalog.champion_name(c)),
                    thousands(option.expected_gold)
                ),
                _ => "Cabe no orçamento no pior caso.".into(),
            };
            let mut step = Step::new(instruction);
            step.entity_ids = ids.iter().map(|s| (*s).to_owned()).collect();
            if order > 1 && option.kind != CraftKind::Merge {
                step.prerequisites.push(
                    "Conclua os passos anteriores do Ornn e espere os dados atualizarem.".into(),
                );
            }
            rec.steps = vec![step];
            if option.expected_gold > 0.0 {
                rec.costs.push(Cost {
                    resource_id: "gold".into(),
                    amount: option.expected_gold,
                });
            }
            if let Some(e) = &option.essence {
                rec.costs.push(Cost {
                    resource_id: format!("essence:{}", e.quality),
                    amount: e.expected,
                });
            }
            rec.effects.push(Effect {
                metric: "Chance da próxima tentativa".into(),
                before: None,
                after: Some(option.chance * 100.0),
                unit: "%".into(),
                evidence: Evidence::Estimated,
            });
            if let Some(worst) = option.worst_gold.filter(|w| *w > 0.0) {
                rec.risks
                    .push(format!("No pior caso, gasta {} de ouro.", thousands(worst)));
            }
            rec.risks.extend(option.risks.clone());
            rec.confidence = Confidence::Medium;
            rec.sources = vec![self.source("/sistemas/craft", None)];
            out.push(rec);
        }
        self.refine(out);
        // An unread stock is asked for in `reading`.
        if let Some(why) = &self.craft.hold_reason
            && self.player.account.gold.is_some()
            && self.craft.essence.is_some()
        {
            let mut rec = self.base(
                Category::Craft,
                Priority::Low,
                &["hold"],
                None,
                "Guarde ouro e essências por enquanto".into(),
                &["account"],
            );
            rec.reason = why.clone();
            rec.steps = vec![Step::new(
                "Não gaste no Ornn agora. O app avisa quando cair um item que vale a pena.",
            )];
            rec.sources = vec![self.source("/sistemas/craft", Some("refinar"))];
            out.push(rec);
        }
    }

    /// One card with the few items that deserve gold, and a plain "no" for the others.
    fn refine(&self, out: &mut Vec<Recommendation>) {
        let steps: Vec<_> = self
            .craft
            .options
            .iter()
            .filter(|o| o.kind == CraftKind::Refine && o.order.is_some())
            .collect();
        let Some(first) = steps.first() else { return };
        let keys: Vec<String> = steps
            .iter()
            .map(|o| format!("{}{}", o.items[0].id, o.to))
            .collect();
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        let mut rec = self.base(
            Category::Craft,
            Priority::Medium,
            &keys,
            None,
            match steps.len() {
                1 => format!("Refine só {} até {}", first.items[0].name, first.to),
                n => format!("Refine só estes {n} itens"),
            },
            &["inventory", "account"],
        );
        for option in &steps {
            if let Some(id) = option.champion_id.as_ref()
                && !rec.champion_ids.contains(id)
            {
                rec.champion_ids.push(id.clone());
            }
        }
        let skipped = self.craft.passing.len();
        rec.reason = format!(
            "{} ficar com você por muito tempo.{}",
            if steps.len() == 1 {
                "É o que vai"
            } else {
                "São os que vão"
            },
            match skipped {
                0 => String::new(),
                1 => " No outro item do time, não gaste: ele vai ser trocado.".into(),
                n => format!(" Nos outros {n} itens do time, não gaste: eles vão ser trocados."),
            }
        );
        rec.steps = steps
            .iter()
            .map(|o| {
                let who = o.champion_id.as_deref();
                Step::new(format!(
                    "{}{}: de {} até {}.",
                    o.items[0].name,
                    who.map_or(String::new(), |c| format!(
                        ", de {}",
                        self.catalog.champion_name(c)
                    )),
                    o.from,
                    o.to
                ))
                .entity(&o.items[0].id)
            })
            .collect();
        rec.costs.push(Cost {
            resource_id: "gold".into(),
            amount: steps.iter().map(|o| o.expected_gold).sum(),
        });
        let mut essence: std::collections::BTreeMap<&str, f64> = Default::default();
        for need in steps.iter().filter_map(|o| o.essence.as_ref()) {
            *essence.entry(&need.quality).or_default() += need.expected;
        }
        rec.costs
            .extend(essence.into_iter().map(|(letter, amount)| Cost {
                resource_id: format!("essence:{letter}"),
                amount,
            }));
        rec.effects = steps
            .iter()
            .filter_map(|o| {
                Some(Effect {
                    metric: o.items[0].name.clone(),
                    before: Some(0.0),
                    after: Some(o.gain? * 100.0),
                    unit: "%".into(),
                    evidence: Evidence::Estimated,
                })
            })
            .collect();
        let worst: f64 = steps.iter().filter_map(|o| o.worst_gold).sum();
        rec.risks = vec![format!(
            "No pior caso, gasta {} de ouro. Até +6 o item nunca perde nível.",
            thousands(worst)
        )];
        rec.confidence = Confidence::Medium;
        rec.sources = vec![self.source("/sistemas/craft", Some("refinar"))];
        out.push(rec);
    }

    fn hunts(&self, out: &mut Vec<Recommendation>) {
        for plan in self.hunts {
            let name = self.catalog.champion_name(&plan.champion_id);
            let Some(current) = plan.zones.iter().find(|z| z.current) else {
                continue;
            };
            let by_gold = self.context.goals.objective_for(&plan.champion_id) == "gold";
            let measured = |z: &crate::hunt::ZoneOption| {
                let seen = z.observed.as_ref().filter(|o| o.reliable)?;
                if by_gold {
                    seen.gold_per_hour
                } else {
                    Some(seen.xp_per_hour)
                }
            };
            let low = |z: &crate::hunt::ZoneOption| {
                measured(z).or(if by_gold {
                    z.estimated_gold
                } else {
                    z.estimated_xp
                }
                .map(|e| e.0))
            };
            let unit = if by_gold { "ouro/h" } else { "XP/h" };
            let Some(now) = measured(current) else {
                continue; // not measured for long enough: the hunts screen shows what exists
            };
            let better = plan
                .zones
                .iter()
                .filter(|z| !z.current && z.fit == ZoneFit::Ideal)
                .filter_map(|z| Some((z, low(z)?)))
                .filter(|(_, v)| *v >= now * MIN_ZONE_GAIN)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((zone, value)) = better {
                let hours = zone.observed.as_ref().filter(|_| measured(zone).is_some());
                let observed = hours.is_some();
                let mut rec = self.base(
                    Category::Hunt,
                    if observed {
                        Priority::High
                    } else {
                        Priority::Medium
                    },
                    &["zone", &zone.zone_id],
                    Some(&plan.champion_id),
                    format!("Leve {name} para {}", zone.name),
                    &["team"],
                );
                rec.reason = format!(
                    "Hoje: {} {unit} em {}. {}: {} {unit}{}.",
                    thousands(now),
                    current.name,
                    zone.name,
                    thousands(value),
                    match hours {
                        Some(o) => format!(", medido em {:.1} h suas", o.hours).replace('.', ","),
                        None => " ou mais, estimado pelo seu ritmo de caça".into(),
                    }
                );
                rec.steps = vec![
                    Step::new(format!(
                        "Abra o mapa (M), escolha {} e confirme.",
                        zone.name
                    ))
                    .entity(format!("zone/{}", zone.zone_id)),
                ];
                rec.effects = vec![Effect {
                    metric: if by_gold {
                        "Ouro por hora".into()
                    } else {
                        "XP por hora".into()
                    },
                    before: Some(now),
                    after: Some(value),
                    unit: unit.into(),
                    evidence: if observed {
                        Evidence::Observed
                    } else {
                        Evidence::Estimated
                    },
                }];
                if let Some(danger) = zone.relative_danger.filter(|d| *d > 1.2) {
                    rec.risks.push(format!(
                        "Os monstros batem cerca de {:.1}× mais forte: confira no mapa se a zona é mortal para {name}.",
                        danger
                    ).replace('.', ","));
                }
                rec.confidence = if observed {
                    Confidence::Medium
                } else {
                    Confidence::Low
                };
                rec.sources = vec![self.source("/sistemas/cacada", Some("zona-certa"))];
                out.push(rec);
            }
            if current.fit == ZoneFit::TooEasy {
                let lost = 1.0 - xp_share(plan.level, current.levels.1);
                if lost > 0.0 && better.is_none() {
                    let mut rec = self.base(
                        Category::Hunt,
                        Priority::Medium,
                        &["easy", &current.zone_id],
                        Some(&plan.champion_id),
                        format!("{} ficou fácil demais para {name}", current.name),
                        &["team"],
                    );
                    rec.reason =
                        format!("Acima da faixa da zona, o XP já caiu {:.0}%.", lost * 100.0);
                    rec.steps = vec![Step::new(
                        "Teste por alguns minutos a próxima zona marcada como Ideal no mapa.",
                    )];
                    rec.confidence = Confidence::High;
                    rec.sources = vec![self.source("/sistemas/cacada", Some("zona-certa"))];
                    out.push(rec);
                }
            }
        }
        // Shared potions: add up every champion with a measured rate.
        let rates: Vec<f64> = self
            .hunts
            .iter()
            .filter_map(|p| {
                p.zones
                    .iter()
                    .find(|z| z.current)?
                    .observed
                    .as_ref()?
                    .potions_per_hour
            })
            .collect();
        let total: f64 = rates.iter().sum();
        if total > 0.0 && !self.player.items.is_empty() {
            let stock = f64::from(self.player.potions());
            let hours = stock / total;
            let wanted = self.context.goals.afk_hours.unwrap_or(1.0);
            if hours < wanted {
                let mut rec = self.base(
                    Category::Hunt,
                    Priority::High,
                    &["potions"],
                    None,
                    format!("Suas poções duram cerca de {hours:.1} h").replace('.', ","),
                    &["inventory"],
                );
                rec.reason =
                    format!("O time medido gasta {total:.0} poções por hora e restam {stock:.0}.");
                rec.steps = vec![
                    Step::new(format!(
                        "Compre pelo menos {:.0} Poções de Vida com o Lojista.",
                        (total * wanted - stock).ceil()
                    ))
                    .entity("item/health-potion"),
                ];
                if rates.len() < self.player.team.iter().filter(|m| m.hunting).count() {
                    rec.risks.push(
                        "Nem todos os campeões foram medidos: o gasto real pode ser maior.".into(),
                    );
                }
                rec.confidence = Confidence::Medium;
                rec.sources = vec![self.source("/sistemas/pocoes", None)];
                out.push(rec);
            }
        }
    }

    /// One line per kind of item, most copies first, saying where to look for them.
    fn piles(&self, list: &[&SortedItem], verb: &str) -> Vec<Step> {
        let mut piles: Vec<(String, Vec<&SortedItem>)> = vec![];
        for s in list {
            let label = s.item.label();
            match piles.iter_mut().find(|(l, _)| *l == label) {
                Some((_, pile)) => pile.push(s),
                None => piles.push((label, vec![s])),
            }
        }
        let shown = 12;
        let more = piles.len() > shown;
        let mut steps: Vec<Step> = piles
            .into_iter()
            .take(shown)
            .map(|(label, pile)| {
                let banked = pile.iter().filter(|s| s.item.location == "bank").count();
                let place = match banked {
                    0 => String::new(),
                    n if n == pile.len() => " (no baú)".into(),
                    n => format!(" ({n} no baú)"),
                };
                let count = if pile.len() > 1 {
                    format!("{}× ", pile.len())
                } else {
                    String::new()
                };
                let mut step = Step::new(format!("{verb} {count}{label}{place}."));
                step.entity_ids = pile.iter().map(|s| s.item.id.clone()).collect();
                step
            })
            .collect();
        if more {
            steps.push(Step::new("Veja a lista completa na tela Inventário."));
        }
        steps
    }

    fn melt(&self, out: &mut Vec<Recommendation>) {
        for letter in QUALITIES.iter().rev() {
            let have = self.craft.essence.as_ref().and_then(|e| e.get(*letter));
            let have = have.copied().unwrap_or(0);
            let missing = self.craft.goals.get(*letter).map_or(0, |g| g.missing());
            let list: Vec<&SortedItem> = self
                .inventory
                .iter()
                .filter(|s| s.destination == Destination::Melt)
                .filter(|s| s.essence.as_ref().is_some_and(|(l, _)| l == letter))
                .collect();
            if list.is_empty() {
                continue;
            }
            let total: u32 = list
                .iter()
                .filter_map(|s| s.essence.as_ref())
                .map(|e| e.1)
                .sum();
            let sale: f64 = list.iter().filter_map(|s| s.item.sell_value).sum();
            let mut rec = self.base(
                Category::Craft,
                if missing > 0 {
                    Priority::High
                } else {
                    Priority::Medium
                },
                &["melt", letter],
                None,
                format!(
                    "Derreta {}: {}",
                    plural(list.len(), "item", "itens"),
                    plural(
                        total as usize,
                        &format!("essência {letter}"),
                        &format!("essências {letter}")
                    )
                ),
                &["inventory", "materials"],
            );
            rec.reason = format!(
                "Ninguém do time usa. {}Vendidos, dariam só {} de ouro.",
                if missing > 0 {
                    format!("Faltam {missing} para refinar os itens que vão ficar. ")
                } else {
                    String::new()
                },
                thousands(sale)
            );
            let spared: Vec<String> = self
                .inventory
                .iter()
                .filter(|s| s.destination != Destination::Melt && s.item.tier != "legendary")
                .filter(|s| s.item.quality == **letter && s.item.refine == 0)
                .filter(|s| !matches!(s.destination, Destination::Sell))
                .filter(|s| crate::ornn::meltable(&s.item))
                .map(|s| s.item.label())
                .collect();
            let mut shortcut = format!(
                "No Ornn, aba Derreter, toque no molde da letra {letter}: ele marca todos de uma vez, menos lendários e refinados."
            );
            if !spared.is_empty() {
                shortcut.push_str(&format!(" Desmarque {}.", spared.join(", ")));
            }
            rec.steps = vec![Step::new(shortcut)];
            rec.steps.extend(self.piles(&list, "Derreta"));
            rec.effects = vec![Effect {
                metric: format!("Essências {letter}"),
                before: Some(f64::from(have)),
                after: Some(f64::from(have + total)),
                unit: "".into(),
                evidence: Evidence::Estimated,
            }];
            rec.risks = vec![
                "Derreter não tem volta. Se pretende montar outro campeão, separe os itens dele antes.".into(),
            ];
            rec.confidence = Confidence::Medium;
            rec.sources = vec![self.source("/sistemas/craft", Some("derreter"))];
            out.push(rec);
        }
    }

    fn inventory(&self, out: &mut Vec<Recommendation>) {
        let mut selling: Vec<&SortedItem> = self
            .inventory
            .iter()
            .filter(|s| s.destination == Destination::Sell)
            .collect();
        selling.sort_by(|a, b| {
            let value = |s: &SortedItem| s.item.sell_value.unwrap_or(0.0);
            (b.item.is_gear().cmp(&a.item.is_gear())).then(value(b).total_cmp(&value(a)))
        });
        let value: f64 = selling.iter().filter_map(|s| s.item.sell_value).sum();
        if selling.is_empty() || value <= 0.0 {
            return;
        }
        let gear = selling.iter().filter(|s| s.item.is_gear()).count();
        let mut rec = self.base(
            Category::Inventory,
            Priority::Low,
            &["sell"],
            None,
            format!("Venda o que sobra: {} de ouro", thousands(value)),
            &["inventory"],
        );
        rec.reason = format!(
            "{} que ninguém do time usa e que não valem derreter, mais {} de venda.",
            plural(gear, "equipamento", "equipamentos"),
            plural(selling.len() - gear, "pilha", "pilhas"),
        );
        rec.steps = self.piles(&selling, "Venda");
        rec.risks =
            vec!["Vender não tem volta. Se pretende montar outro campeão, confira antes. O app não conhece os preços do Mercado entre jogadores.".into()];
        rec.effects = vec![Effect {
            metric: "Ouro".into(),
            before: self.player.account.gold,
            after: self.player.account.gold.map(|g| g + value),
            unit: "ouro".into(),
            evidence: Evidence::Observed,
        }];
        rec.sources = vec![self.source("/sistemas/equipamento", Some("itens-de-venda"))];
        out.push(rec);
    }

    fn goals(&self, out: &mut Vec<Recommendation>) {
        for mission in self
            .player
            .missions
            .iter()
            .filter(|m| !m.claimed && m.target > 0.0 && m.ends_at > self.context.now)
        {
            let share = mission.progress / mission.target;
            let done = share >= 1.0;
            if share < 0.8 {
                continue;
            }
            let label = mission_label(self.catalog, mission);
            let mut rec = self.base(
                Category::Progression,
                if done { Priority::High } else { Priority::Low },
                &["mission", &mission.id],
                None,
                if done {
                    format!("Receba a missão: {label}")
                } else {
                    format!("Missão quase pronta: {label}")
                },
                &["missions"],
            );
            rec.reason = format!("Progresso de {:.0}%.", share.min(1.0) * 100.0);
            rec.steps = vec![Step::new(if done {
                "Abra o Diário (J) e receba o prêmio."
            } else {
                "Continue com essa atividade até completar."
            })];
            rec.confidence = Confidence::High;
            rec.sources = vec![self.source("/sistemas/missoes", None)];
            out.push(rec);
        }
    }
}

pub fn mission_label(catalog: &Catalog, mission: &crate::state::Mission) -> String {
    let subject = mission.subject.as_deref().unwrap_or_default();
    let hours = || format!("{:.0} h", mission.target / 3_600_000.0);
    match mission.metric.as_str() {
        "champion" => format!("caçar {} com {}", hours(), catalog.champion_name(subject)),
        "hunt" => format!("caçar {}", hours()),
        "zone" => format!("caçar {} em {}", hours(), catalog.zone_name(subject)),
        "kills" => format!("abater {} monstros", thousands(mission.target)),
        "gear" => format!("achar {} equipamentos", thousands(mission.target)),
        "refine" => format!("refinar {} vezes", thousands(mission.target)),
        "melt" => format!("derreter {} itens", thousands(mission.target)),
        other => format!("{other} {}", thousands(mission.target)),
    }
}
