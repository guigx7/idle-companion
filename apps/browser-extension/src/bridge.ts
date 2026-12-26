/** Isolated world: validates what came from the page and forwards it to the service worker. */
import { CHANNEL, GAME_ID, SCHEMA_VERSION, type Snapshot } from "./protocol";

const MAX_BYTES = 900_000;
const SECTIONS = new Set(["me", "champions", "missions", "claim", "vault", "gear", "trees"]);

window.addEventListener("message", (event) => {
  if (event.source !== window || event.origin !== location.origin) return;
  const data = event.data as { channel?: unknown; body?: unknown } | null;
  if (data?.channel !== CHANNEL || typeof data.body !== "string" || data.body.length > MAX_BYTES) return;
  let message: { account?: unknown; name?: unknown; at?: unknown; sections?: unknown };
  try {
    message = JSON.parse(data.body);
  } catch {
    return;
  }
  const { account, name, at, sections } = message;
  if (typeof account !== "string" || !/^[0-9a-f]{32}$/.test(account) || typeof at !== "number") return;
  if (typeof sections !== "object" || sections === null) return;
  if (!Object.keys(sections).every((key) => SECTIONS.has(key))) return;
  const snapshot: Snapshot = {
    gameId: GAME_ID,
    schemaVersion: SCHEMA_VERSION,
    accountKey: account,
    displayName: typeof name === "string" ? name : undefined,
    eventId: crypto.randomUUID(),
    capturedAt: at,
    source: "live",
    sections: sections as Record<string, unknown>,
  };
  // Fails when the extension was just updated; the next page load reconnects.
  chrome.runtime.sendMessage(snapshot).catch(() => undefined);
});
