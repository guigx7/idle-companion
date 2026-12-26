import { describe, expect, it } from "vitest";
import { HuntTotals, champions, character, claim, identity, urgentKey } from "../src/sanitize";

// Shapes follow what was observed in the game; every value is invented.
const me = {
  user: { id: "raw-user-id", email: "someone@example.test", isAdmin: false },
  character: {
    id: "c", name: "Fulano", championId: "yone", level: 9, gold: 10, rewards: 3, voteUntil: 1,
    tree: { ranks: { root: 1 }, budget: 9, spent: 1, cooldownFactors: [1] },
    inventory: [{ id: "i", itemId: "dagger", quality: "C", foundBy: "yone", sockets: [{ kind: "gem", secret: 1 }] }],
  },
};
const response = (settledUntil: number) => ({
  team: [{ championId: "yone", focused: true, hunting: true, crowned: false, locked: false }],
  openSlots: 2,
  idle: { startedAt: 1000, settledUntil, xpGained: 5, goldGained: 2, kills: 1, zoneId: "mid-lane", resumeAt: null },
  outcome: { dealt: { "q|physical": 10 }, taken: {}, potionsUsed: { "health-potion": 1 } },
  replay: { state: { rng: 123456789, bossPity: 2 } },
});

describe("sanitize", () => {
  it("never forwards personal data or simulator state", () => {
    const sent = JSON.stringify([
      character(me.character),
      champions({ champions: [{ id: "yone", level: 9, skin: "x", worn: [{ id: "i", extra: 1 }] }] }),
      claim(response(2000), new HuntTotals()),
    ]);
    for (const forbidden of ["email", "example.test", "raw-user-id", "rng", "bossPity", "replay", "secret", "skin", "voteUntil"]) {
      expect(sent).not.toContain(forbidden);
    }
    expect(identity(me)).toEqual({ id: "raw-user-id", name: "Fulano" });
  });

  it("does not add up a repeated response", () => {
    const totals = new HuntTotals();
    claim(response(2000), totals);
    claim(response(2000), totals);
    const last = claim(response(4000), totals) as any;
    expect(last.telemetry.dealt["q|physical"]).toBe(20);
    expect(last.sessionPotions).toBe(2);
  });

  it("omits potions when the hunt was not watched from the start", () => {
    expect(claim(response(900_000), new HuntTotals())).not.toHaveProperty("sessionPotions");
  });

  it("flags only meaningful changes as urgent", () => {
    const a = claim(response(2000), new HuntTotals())!;
    const b = claim(response(4000), new HuntTotals())!;
    expect(urgentKey(a)).toBe(urgentKey(b));
    (b.team as any[])[0].hunting = false;
    expect(urgentKey(a)).not.toBe(urgentKey(b));
  });

  it("ignores unknown shapes", () => {
    for (const bad of [null, 1, "x", [], {}, { team: 3 }]) {
      expect(claim(bad, new HuntTotals())).toBeNull();
      expect(champions(bad)).toBeNull();
      expect(character(bad)).toBeNull();
      expect(identity(bad)).toBeNull();
    }
  });
});
