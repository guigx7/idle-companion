/**
 * Allowlist applied inside the page, before anything is handed to the extension.
 * Whatever is not listed here is dropped: e-mail, admin flags, chat, friends, payments, and the
 * simulator state (`replay`), whose random seed would allow predicting outcomes.
 */
type Json = Record<string, unknown>;

const isObject = (value: unknown): value is Json =>
  typeof value === "object" && value !== null && !Array.isArray(value);

function pick(source: unknown, keys: readonly string[]): Json {
  const out: Json = {};
  if (!isObject(source)) return out;
  for (const key of keys) if (source[key] !== undefined) out[key] = source[key];
  return out;
}

const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);

const CHARACTER = [
  "championId", "level", "xp", "xpToLevel", "gold", "hp", "maxHp", "power", "bagUsed", "bagSize",
  "stats", "zoneId", "location",
] as const;
const ITEM = [
  "id", "itemId", "name", "tier", "slot", "stats", "sellValue", "band", "equipped", "quality",
  "bought", "count", "refine", "refineFails", "locked",
] as const;
const TREE = ["version", "ranks", "budget", "spent", "feats", "pending"] as const;
const MEMBER = [
  "championId", "slot", "level", "xp", "xpToLevel", "hp", "maxHp", "zoneId", "lastZone", "hunting",
  "deadUntil", "restUntil", "focused", "ended", "bagFull", "treePending",
] as const;
const WORN = ["id", "itemId", "quality", "refine"] as const;
const MISSION = ["id", "kind", "metric", "subject", "target", "progress", "claimed", "endsAt"] as const;

function item(raw: unknown): Json {
  const clean = pick(raw, ITEM);
  const sockets = isObject(raw) ? list(raw.sockets) : [];
  if (sockets.length) clean.sockets = sockets.map((s) => pick(s, ["kind", "stat", "pct", "value"]));
  return clean;
}

export function character(raw: unknown): Json | null {
  if (!isObject(raw) || typeof raw.championId !== "string") return null;
  const out = pick(raw, CHARACTER);
  if (isObject(raw.tree)) out.tree = pick(raw.tree, TREE);
  if (Array.isArray(raw.inventory)) out.inventory = raw.inventory.map(item);
  return out;
}

/** What a champion out of focus wears; the game asks for it when the bag opens. */
export function gear(raw: unknown): Json | null {
  if (!isObject(raw) || !Array.isArray(raw.inventory)) return null;
  return { worn: raw.inventory.filter((i) => isObject(i) && i.equipped === true).map(item) };
}

export function tree(raw: unknown): Json | null {
  return isObject(raw) && isObject(raw.tree) ? pick(raw.tree, TREE) : null;
}

/** Bank chest and materials. Wallet, cosmetics and purchases stay out. */
export function vault(raw: unknown): Json | null {
  if (!isObject(raw) || !Array.isArray(raw.items)) return null;
  const out: Json = { items: raw.items.map(item) };
  if (isObject(raw.materials) && isObject(raw.materials.items)) {
    out.materials = Object.fromEntries(
      Object.entries(raw.materials.items).map(([id, value]) => [id, isObject(value) ? value.count : value]),
    );
  }
  return out;
}

export interface Identity {
  /** Raw id: hashed immediately by the caller and never forwarded. */
  id: string;
  name?: string;
}

export function identity(me: unknown): Identity | null {
  if (!isObject(me) || !isObject(me.user) || typeof me.user.id !== "string") return null;
  const name = isObject(me.character) ? me.character.name : undefined;
  return { id: me.user.id, name: typeof name === "string" ? name.slice(0, 60) : undefined };
}

export function champions(raw: unknown): Json | null {
  if (!isObject(raw) || !Array.isArray(raw.champions)) return null;
  return {
    champions: raw.champions.map((entry) => ({
      ...pick(entry, ["id", "level", "power"]),
      worn: isObject(entry) ? list(entry.worn).map((w) => pick(w, WORN)) : [],
    })),
  };
}

export function missions(raw: unknown): Json | null {
  if (!isObject(raw) || !Array.isArray(raw.missions)) return null;
  return { missions: raw.missions.map((m) => pick(m, MISSION)) };
}

type Totals = Record<string, number>;

const add = (into: Totals, from: unknown): void => {
  if (!isObject(from)) return;
  for (const [key, value] of Object.entries(from)) {
    if (typeof value === "number" && Number.isFinite(value)) into[key] = (into[key] ?? 0) + value;
  }
};

/** Watching from the first minute counts as having seen the whole hunt. */
const FULL_SESSION_MS = 60_000;

/** Adds up per-response damage and potions of the hunt on screen, ignoring repeated responses. */
export class HuntTotals {
  private key = "";
  private settled = 0;
  private complete = false;
  private dealt: Totals = {};
  private taken: Totals = {};
  private potions: Totals = {};

  update(champion: unknown, idle: unknown, outcome: unknown): Json {
    if (!isObject(idle) || typeof idle.startedAt !== "number" || typeof idle.settledUntil !== "number") {
      return {};
    }
    const key = `${String(champion)}:${idle.startedAt}`;
    if (key !== this.key) {
      this.key = key;
      this.settled = 0;
      this.complete = idle.settledUntil - idle.startedAt < FULL_SESSION_MS;
      this.dealt = {};
      this.taken = {};
      this.potions = {};
    }
    if (idle.settledUntil > this.settled && isObject(outcome)) {
      this.settled = idle.settledUntil;
      add(this.dealt, outcome.dealt);
      add(this.taken, outcome.taken);
      add(this.potions, outcome.potionsUsed);
    }
    const out: Json = { telemetry: { dealt: { ...this.dealt }, taken: { ...this.taken } } };
    if (this.complete) {
      out.sessionPotions = Object.values(this.potions).reduce((sum, n) => sum + n, 0);
    }
    return out;
  }
}

export function claim(raw: unknown, totals: HuntTotals): Json | null {
  if (!isObject(raw) || !Array.isArray(raw.team)) return null;
  const team = raw.team.map((member) => pick(member, MEMBER));
  const focused = team.find((member) => member.focused === true);
  const out: Json = {
    team,
    idle: pick(raw.idle, ["startedAt", "settledUntil", "xpGained", "goldGained", "kills", "zoneId"]),
    ...totals.update(focused?.championId, raw.idle, raw.outcome),
  };
  if (typeof raw.openSlots === "number") out.openSlots = raw.openSlots;
  const sheet = character(raw.character);
  if (sheet) out.character = sheet;
  return out;
}

/** Changes the player should see right away; anything else waits for the next batch. */
export function urgentKey(section: Json): string {
  const team = list(section.team) as Json[];
  return JSON.stringify([
    team.map((m) => [m.championId, m.level, m.zoneId, m.hunting, m.focused, m.ended, m.bagFull]),
    section.openSlots,
    isObject(section.character) && isObject(section.character.tree) ? section.character.tree.spent : null,
  ]);
}
