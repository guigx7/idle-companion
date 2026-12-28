/** In-memory backend with invented data. Types come from Rust, so contract changes break the build. */
import type {
  BuildView, Comparison, Game, HuntView, InventoryView, Item, Names, OrnnView, Overview, Profile, Recommendation, Request, Simulation, TrackedRecommendation,
} from "@idle-companion/game-contracts";
import { vi } from "vitest";

const now = Date.now();
const names: Names = { champions: { yone: "Yone", yasuo: "Yasuo" }, zones: { mid: "Rota do Meio", krugs: "Krugs" } };
const item = (id: string, name: string, over: Partial<Item> = {}): Item => ({
  id, itemId: id, name, tier: "basic", quality: "C", refine: 0, stats: { ad: 10 }, statsObserved: true, sellValue: 100, bandBorn: 1, bandRaised: 1,
  count: 1, locked: false, bought: false, refineFails: 0, sockets: 0, location: "bag", wornBy: null, ...over,
});
const sword = item("sword", "Espada", { wornBy: "yone", location: "worn" });
const axe = item("axe", "Machado", { quality: "A", stats: { ad: 30 } });
const rune = item("rune", "Runa", { locked: true });

const profile = (id: string, displayName: string, isDemo = false): Profile => ({
  id, gameId: "legends-idle", displayName, isDemo, createdAt: now, lastSeenAt: now, snapshotId: "s",
  goals: { objective: "balanced", actorObjectives: {}, priorityActors: [], reserves: {}, afkHours: null },
});
const recommendation = (id: string, title: string, champion: string): Recommendation => ({
  id, gameId: "legends-idle", profileId: "p1", championIds: [champion], category: "gear", priority: "high", title, reason: `Motivo de ${title}`,
  steps: [{ instruction: `Faça ${title}`, entityIds: [], prerequisites: [] }], objective: "Balanceado", costs: [], effects: [], risks: [], blockers: [],
  confidence: "high", sources: [], snapshotId: "s", ruleVersion: "li-1+x", dataObservedAt: now, generatedAt: now,
});
const game = (id: string, name: string, capabilities: Game["capabilities"]): Game => ({
  descriptor: { id, name, website: "https://example.test", knowledgeUrl: null, snapshotSchema: 1, ruleset: "1", objectives: [["balanced", "Balanceado"], ["gold", "Ouro"]] },
  capabilities,
});

const overview: Overview = {
  names, potions: 12, knowledgeReady: true, missions: [], day: [{ championId: "yone", hours: 5, xp: 1200, levels: 2 }], account: { gold: 5000, bagUsed: 3, bagSize: 60, openSlots: 2 },
  champions: (["yone", "yasuo"] as const).map((id, i) => ({
    id, level: 18 - i, power: 10, freePoints: 2, stats: null, tree: null, worn: i ? [] : [sword], rate: null, hoursToLevel: null, statsSeenAt: null, seenAt: now, gearSeenAt: now, gearOutdated: i === 1, chase: [],
    outlooks: i ? {} : { sword: { lasts: false, reason: "Item básico: um lendário toma o lugar dele.", refineTo: 0 } },
    team: { championId: id, slot: i + 1, level: 18, xp: 1, xpToLevel: 10, hp: 5, maxHp: 10, zoneId: "mid", lastZone: null, hunting: i === 0, focused: i === 0, deadUntil: 0, restUntil: null, ended: null, bagFull: false, treePending: false },
  })),
};
const inventory: InventoryView = {
  names,
  items: [
    { item: sword, destination: "worn", championId: "yone", reason: "Em uso.", essence: null },
    { item: axe, destination: "equip", championId: "yone", reason: "Melhora Yone.", essence: null },
    { item: rune, destination: "keep", championId: null, reason: "Trancado por você.", essence: null },
  ],
};
const tree: BuildView["tree"] = {
  champion: "yone", combos: [], paths: [{ name: "Lâmina", summary: "", items: [] }],
  nodes: ["Corte", "Fúria"].map((name, i) => ({ id: `x${i + 1}`, name, skill: "Q", path: 0, row: i + 1, kind: "talent", gate: i * 6, costs: [1, 1], effects: [], feat: null, synergies: [] })),
};
const build: BuildView = {
  names, tree, target: [],
  gear: {
    championId: "yone", objective: "balanced", level: 18, current: [sword], proposed: [axe], damageChange: 0.2, enduranceChange: 0, derivedStats: false, calibrated: true,
    swaps: [{ add: axe, remove: sword, takenFrom: null, gain: 0.12, damageChange: 0.2, enduranceChange: 0, unevaluated: ["Passiva do Machado"] }],
  },
  talents: {
    championId: "yone", free: 2, spent: 4, budget: 6, path: "Lâmina", pathSummary: "", pathItems: [], ranks: {},
    steps: [{ nodeId: "x1", name: "Corte", path: "Lâmina", fromRank: 0, toRank: 2, cost: 2, totalAfter: 6, atLevel: 6, affordableNow: true, gain: 0.03, effects: ["Dano +3%."] }],
    blocked: [{ nodeId: "x2", name: "Fúria", blocker: { type: "gate", need: 6, have: 2 } }],
  },
};
const ornn: OrnnView = { names, plan: { gold: 5000, reserved: 0, spendable: 5000, essence: null, goals: {}, options: [], passing: [{ championId: "yone", item: sword, reason: "Item básico." }], holdReason: "Informe suas essências." } };
const hunts: HuntView = {
  names,
  sessions: [0, 1].map((i) => ({ hours: 1, xpPerHour: 1200, goldPerHour: 300, killsPerHour: 50, session: { actorId: "yone", placeId: "mid", startedAt: now - (i + 1) * 3_600_000, lastAt: now, metrics: { xp: 1200 }, context: {}, source: "live" } })),
  plans: [{
    championId: "yone", level: 18, hoursToLevel: 2,
    zones: [
      { zoneId: "mid", name: "Rota do Meio", levels: [15, 45], opensAt: 13, fit: "ideal", current: true, xpPerKill: 10, goldPerKill: 1, estimatedXp: null, estimatedGold: null, relativeDanger: 1, killsPerItem: null, observed: { hours: 1, sessions: 1, xpPerHour: 1200, goldPerHour: 300, killsPerHour: 50, potionsPerHour: null, lastAt: now, reliable: true } },
      { zoneId: "krugs", name: "Krugs", levels: [30, 60], opensAt: 18, fit: "dangerous", current: false, xpPerKill: 20, goldPerKill: 1, estimatedXp: [900, 2400], estimatedGold: [100, 400], relativeDanger: 2, killsPerItem: null, observed: null },
    ],
  }],
};
const comparison: Comparison = { level: 18, damageChange: 0.2, enduranceChange: -0.1, unevaluated: [], warnings: [] };

export function createBackend(options: { profiles?: Profile[]; games?: Game[] } = {}) {
  let profiles = options.profiles ?? [profile("p1", "Conta principal"), profile("p2", "Conta reserva")];
  let recommendations: TrackedRecommendation[] = [
    { state: "open", recommendation: recommendation("a", "Equipe o Machado", "yone") },
    { state: "open", recommendation: recommendation("b", "Gaste pontos", "yasuo") },
  ];
  const simulate = (history: string[]): Simulation => ({
    history, spent: 4 + history.length, budget: 6, levelNeeded: 4 + history.length, damageChange: null, enduranceChange: null,
    nodes: [
      { nodeId: "x1", rank: history.length, nextCost: history.length < 2 ? 1 : null, blocker: history.length < 2 ? null : { type: "maxRank" } },
      { nodeId: "x2", rank: 0, nextCost: null, blocker: { type: "gate", need: 6, have: history.length } },
    ],
  });
  const ask = vi.fn(async (r: Request): Promise<unknown> => {
    switch (r.command) {
      case "games": return options.games ?? [game("legends-idle", "Legends Idle", ["roster", "inventory", "gear", "crafting", "activity_tracking", "wiki"]), game("cookie", "Cookie Idle", ["resources"])];
      case "profiles": return profiles;
      case "startDemo": profiles = [profile("demo", "Demonstração", true)]; return "demo";
      case "recommendations": return recommendations;
      case "setRecommendationState": recommendations = recommendations.map((t) => (t.recommendation.id === r.id ? { ...t, state: r.state } : t)); return null;
      case "setGoals": profiles = profiles.map((p) => (p.id === r.profileId ? { ...p, goals: r.goals } : p)); return null;
      case "import": throw "O arquivo não é uma exportação válida do Idle Companion.";
      case "knowledge": return { version: "v", collectedAt: now, coverage: { kinds: {}, errors: [] } };
      case "view": {
        const params = r.params as { history?: string[] };
        return { overview, inventory, build, ornn, hunts, compare: comparison, simulate: simulate(params.history ?? []) }[r.name];
      }
      case "saveManual": case "deleteProfile": case "setPreference": case "preference": return null;
      default: return [];
    }
  });
  return { ask };
}
