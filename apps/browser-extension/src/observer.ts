/**
 * Runs in the page. Reads a copy of responses the game requested for itself: it never sends a
 * request, never changes one, and never touches the interface.
 */
import { CHANNEL } from "./protocol";
import * as clean from "./sanitize";

const BATCH_MS = 10_000;
/** Items on the move: the app compares reading times, so these go out almost at once. */
const ITEMS_MS = 400;
const WATCHED: Record<string, true> = {
  "/api/me": true,
  "/api/champions": true,
  "/api/missions": true,
  "/api/idle/claim": true,
  "/api/bank": true,
};
/** Requested by the game itself when the player opens the bag. */
const PER_CHAMPION = /^\/api\/(?:(inventory\/champion)\/([a-z0-9-]+)|trees\/([a-z0-9-]+)\/pve)$/;

type Sections = Record<string, unknown>;

let account: { key: string; name?: string } | null = null;
let pending: Sections = {};
let timer: number | undefined;
let due = Infinity;
let lastUrgent = "";
const totals = new clean.HuntTotals();

async function pseudonym(id: string): Promise<string> {
  const bytes = new TextEncoder().encode(`legends-idle:${id}`);
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return Array.from(digest.slice(0, 16), (b) => b.toString(16).padStart(2, "0")).join("");
}

function flush(): void {
  if (timer !== undefined) clearTimeout(timer);
  timer = undefined;
  due = Infinity;
  if (!account || Object.keys(pending).length === 0) return;
  const message = { account: account.key, name: account.name, at: Date.now(), sections: pending };
  pending = {};
  window.postMessage({ channel: CHANNEL, body: JSON.stringify(message) }, location.origin);
}

function schedule(delay: number): void {
  if (delay === 0) return flush();
  const at = Date.now() + delay;
  if (at >= due) return;
  if (timer !== undefined) clearTimeout(timer);
  due = at;
  timer = window.setTimeout(flush, delay);
}

async function observe(path: string, body: unknown): Promise<void> {
  if (path === "/api/me") {
    const who = clean.identity(body);
    if (!who) return;
    const key = await pseudonym(who.id);
    if (account && account.key !== key) {
      // Another account signed in: never mix its data with what was waiting.
      pending = {};
      lastUrgent = "";
    }
    account = { key, name: who.name };
    const sheet = clean.character((body as { character?: unknown }).character);
    if (sheet) pending.me = { character: sheet };
    schedule(0);
  } else if (path === "/api/champions") {
    const roster = clean.champions(body);
    if (roster) pending.champions = roster;
    schedule(ITEMS_MS);
  } else if (path === "/api/missions") {
    const missions = clean.missions(body);
    if (missions) pending.missions = missions;
    schedule(BATCH_MS);
  } else if (path === "/api/bank") {
    const vault = clean.vault(body);
    if (vault) pending.vault = vault;
    schedule(ITEMS_MS);
  } else if (path !== "/api/idle/claim") {
    const [, isGear, wearer, planter] = PER_CHAMPION.exec(path) ?? [];
    const [section, id, data] = isGear ? ["gear", wearer!, clean.gear(body)] as const : ["trees", planter!, clean.tree(body)] as const;
    if (data) pending[section] = { ...(pending[section] as Sections | undefined), [id]: data };
    schedule(ITEMS_MS);
  } else {
    const claim = clean.claim(body, totals);
    if (!claim) return;
    const previous = pending.claim as { character?: Record<string, unknown> } | undefined;
    const sheet = claim.character as Record<string, unknown> | undefined;
    const bagChanged = sheet?.inventory !== undefined;
    // The bag only comes when it changes: do not lose it inside a batch.
    if (sheet && !sheet.inventory && previous?.character?.inventory &&
        previous.character.championId === sheet.championId) {
      sheet.inventory = previous.character.inventory;
    }
    pending.claim = claim;
    const urgent = clean.urgentKey(claim);
    schedule(urgent !== lastUrgent ? 0 : bagChanged ? ITEMS_MS : BATCH_MS);
    lastUrgent = urgent;
  }
}

const original = window.fetch;
window.fetch = new Proxy(original, {
  apply(target, self, args: Parameters<typeof fetch>) {
    const result = Reflect.apply(target, self, args) as Promise<Response>;
    result.then(
      (response) => {
        const url = new URL(response.url || location.href);
        if (!response.ok || url.origin !== location.origin || !(WATCHED[url.pathname] || PER_CHAMPION.test(url.pathname))) return;
        response.clone().json().then((body) => observe(url.pathname, body)).catch(() => undefined);
      },
      () => undefined,
    );
    return result;
  },
});

addEventListener("pagehide", flush);
