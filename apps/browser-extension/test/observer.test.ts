// @vitest-environment jsdom
// @vitest-environment-options {"url":"https://legendsidle.lol/jogar"}
import { beforeAll, expect, it, vi } from "vitest";
import type { Snapshot } from "../src/protocol";

const sent: Snapshot[] = [];
const requested: string[] = [];
const BODIES: Record<string, unknown> = {
  "/api/me": { user: { id: "secret-id", email: "someone@example.test" }, character: { name: "Fulano", championId: "yone", level: 3, inventory: [] } },
  "/api/friends": { friends: ["other"] },
  "/api/bank": { wallet: { lp: 9 }, items: [{ id: "i", itemId: "axe", secret: 1 }], materials: { items: { "essence-c": 3 } } },
  "/api/inventory/champion/yasuo": { championId: "yasuo", inventory: [{ id: "a", equipped: true }, { id: "b", equipped: false }] },
  "/api/trees/yasuo/pve": { tree: { ranks: { root: 1 }, revision: 3 } },
};

beforeAll(async () => {
  window.fetch = vi.fn(async (input: RequestInfo | URL) => {
    const url = new URL(String(input), location.href);
    requested.push(url.pathname);
    const response = new Response(JSON.stringify(BODIES[url.pathname] ?? {}));
    Object.defineProperty(response, "url", { value: url.href });
    return response;
  });
  // jsdom leaves `source` and `origin` empty on postMessage; browsers fill both.
  window.postMessage = ((data: unknown) =>
    window.dispatchEvent(new MessageEvent("message", { data, origin: location.origin, source: window }))) as typeof window.postMessage;
  vi.stubGlobal("chrome", { runtime: { sendMessage: async (m: Snapshot) => void sent.push(m) } });
  await import("../src/bridge");
  await import("../src/observer");
});

it("passes the page its own untouched response and forwards a clean copy", async () => {
  const body = await (await window.fetch("/api/me")).json();
  expect(body).toEqual(BODIES["/api/me"]);
  await vi.waitFor(() => expect(sent).toHaveLength(1));
  expect(sent[0]).toMatchObject({ gameId: "legends-idle", displayName: "Fulano", source: "live" });
  expect(sent[0]!.accountKey).toMatch(/^[0-9a-f]{32}$/);
  expect(JSON.stringify(sent)).not.toMatch(/secret-id|example\.test/);
});

it("ignores other endpoints and never makes a request of its own", async () => {
  await window.fetch("/api/friends");
  await window.fetch("https://elsewhere.test/api/me");
  await new Promise((r) => setTimeout(r, 20));
  expect(sent).toHaveLength(1);
  expect(requested).toEqual(["/api/me", "/api/friends", "/api/me"]);
});

it("refuses forged page messages", async () => {
  const forge = (data: unknown, origin = location.origin) =>
    window.dispatchEvent(new MessageEvent("message", { data, origin, source: window }));
  const body = JSON.stringify({ account: "a".repeat(32), at: 1, sections: { me: {} } });
  forge({ channel: "idle-companion:observed", body }, "https://evil.test");
  forge({ channel: "idle-companion:observed", body: "{" });
  forge({ channel: "idle-companion:observed", body: JSON.stringify({ account: "a".repeat(32), at: 1, sections: { shell: 1 } }) });
  forge({ channel: "idle-companion:observed", body: JSON.stringify({ account: "me", at: 1, sections: {} }) });
  expect(sent).toHaveLength(1);
});

it("reads what the bag window loads, without wallet or unknown fields", async () => {
  for (const path of ["/api/bank", "/api/inventory/champion/yasuo", "/api/trees/yasuo/pve", "/api/me"]) await window.fetch(path);
  await vi.waitFor(() => expect(sent).toHaveLength(2));
  expect(sent[1]!.sections).toMatchObject({
    vault: { items: [{ id: "i", itemId: "axe" }], materials: { "essence-c": 3 } },
    gear: { yasuo: { worn: [{ id: "a", equipped: true }] } },
    trees: { yasuo: { ranks: { root: 1 } } },
  });
  expect(JSON.stringify(sent[1])).not.toMatch(/wallet|secret|revision/);
});
