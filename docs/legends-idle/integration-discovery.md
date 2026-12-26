# Legends Idle — integration discovery (Phase 0)

Investigated on **2026-12-26** with the account owner's consent, in the owner's own logged-in Chrome tab.
No credentials, cookies or tokens were read. Examples below are anonymised.

## Conclusion

| Question | Answer | Evidence |
|---|---|---|
| Official public/partner API? | **None found.** | Wiki (554 sitemap URLs), landing page and client bundles contain no API or export documentation. |
| Published rule about third-party tools? | **None found — not the same as permission.** `pending_verification` with the developers (Discord `discord.gg/legendsidle`). | Full-text search in wiki system pages, changelog and client strings. |
| Is state in the DOM? | Only partially. The world is `<canvas>`; the HUD exposes a few unlabelled numbers. | `/jogar` has 2 canvases, ~380 nodes. |
| Is state in responses the page already receives? | **Yes, almost everything.** | `GET /api/me`, `GET /api/champions`, `GET /api/missions`, `POST /api/idle/claim`. |
| Every active champion, or only the focused one? | **All active ones** (level, HP, zone, status). Detailed attributes/tree only for the focused one. | `team[]` in `/api/idle/claim`; `worn[]` in `/api/champions`. |

### Chosen strategy: passive observation

A browser extension reads a **copy** of the responses the game page requested for itself.

- It never issues a request to the game. This is a correctness requirement too: the account's focus and
  "active screen" are session state, and `/api/idle/claim` is a mutating POST.
- It never changes a request or a response, and never clicks.
- It only looks at seven endpoints and forwards an **allowlist** of fields. E-mail, admin flags, chat, friends,
  payments and other players are dropped inside the page, before leaving it.
- `replay.state` is **deliberately discarded at the source**. It carries the simulator state including `rng`
  and boss pity counters; using it would allow predicting random outcomes, which is cheating, not advising.
- `/api/content/pack` is a proprietary packed binary (`LIP1` magic). It is **not** decoded. Static data comes from
  the public wiki (`robots.txt`: `Allow: /`).
- `legendsidle.lol` answers 403 to non-browser clients. We do not work around that.

If the developers object, the connector can be removed without touching the rest of the app: import and manual
entry use the same `RawSnapshot` contract.

## Observed behaviour

- `/api/idle/claim` arrives every ~2.0 s (30 intervals: 1.75–2.31 s) while the tab is active.
- When the game is opened elsewhere the tab shows "O jogo foi aberto em outra tela" and stops requesting.
- `idle.xpGained/goldGained/kills` are **cumulative since `idle.startedAt`**: sessions are deduplicated by
  `(champion, startedAt)` and never summed from deltas.
- Clocks are Unix milliseconds. XP, gold, HP and levels are integers; attributes are floats.
- Closing the tab stops telemetry. Hunting continues server-side for up to 12 h; the app must show
  *disconnected / last known data*.

## Capability matrix

Frequencies: **2 s** = every claim while the tab is active; **load** = page load / after account changes.

| Group | Field | Source | Status | Example | Frequency | Notes / fallback |
|---|---|---|---|---|---|---|
| Account | stable id | `me.user.id` | verified_live | `a1b2…` | load | SHA-256 in the page; raw id never leaves it |
| Account | nickname | `me.character.name` | verified_live | `player` | load | label only |
| Account | gold | `character.gold` | verified_live | `106814` | 2 s | shared |
| Account | bag used/size | `character.bagUsed/bagSize` | verified_live | `24 / 61` | 2 s | |
| Account | XP/gold buffs | — | pending_verification | | | HUD shows "+50%"; field not identified |
| Team | active champions, slot, focus | `claim.team[]` | verified_live | slot 1 `yone`, slot 2 `yasuo` | 2 s | |
| Team | hunting / ended / dead / bag full | `team[].hunting, ended, deadUntil, restUntil, bagFull` | verified_live | `hunting: true` | 2 s | only `ended: null` was seen; other values pass through |
| Team | open slots | `claim.openSlots` | verified_live | `2` | 2 s | |
| Champion | level, XP, HP, mana, zone | `team[]` | verified_live | lvl 17, 38618/50505 | 2 s | all active champions |
| Champion | roster level / power | `/api/champions` | verified_live | 19 entries | load | |
| Champion | full attributes | `me.character.stats` | verified_live | `ad: 234.25` | load | **focused champion only**; others age visibly |
| Talents | ranks, budget, spent | `character.tree` | verified_live | `{root:1,x1:6,x2:6,x3:3,z1:1}` | 2 s | focused only. Node ids equal wiki anchors |
| Talents | feat counters | `tree.feats` | verified_live | `kill:q: 388` | 2 s | focused only |
| Equipment | worn instances | `/api/champions worn[]` | verified_live | `{id,itemId,quality,refine}` | load | every champion |
| Inventory | instances, stats, quality, band, sell value | `character.inventory[]` | verified_live | `long-sword`, `C`, `ad: 8.2` | load / change | includes worn items of the focused champion |
| Inventory | sockets, refine fails/gold, mana flow, finder | `inventory[].*` | verified_live | `refineFails: 2` | load / change | |
| Inventory | refine level in bag items | `inventory[].refine` | pending_verification | | | seen in `worn[]`; absent on +0 bag items |
| Inventory | lock flag | `inventory[].locked` | pending_verification | | | no locked item in the sample; name assumed |
| Inventory | potions | `inventory[] slot=consumable` | verified_live | 107 | load / 2 s | |
| Inventory | bank chest | `/api/bank` | verified_live (empty) | `items: []` | bag opened | requested by the game itself when the bag opens |
| Inventory | materials (essence, coins, embers) | `/api/bank materials.items` | pending_verification | `{}` | bag opened | only an empty map observed; numbers and `{count}` are accepted, anything else stays unknown |
| Inventory | items of other champions | `/api/inventory/champion/{id}` | verified_live | `{championId, level, inventory[]}` | bag opened | |
| Talents | tree of other champions | `/api/trees/{id}/pve` | verified_live | `{tree: {ranks, spent, budget, feats}}` | bag opened | |
| Ornn | rules, chances, costs, pity | wiki | derived | | knowledge sync | shown in game before each attempt |
| Hunt | session time, XP, gold, kills | `claim.idle` | verified_live | 188 s, 12928 XP, 50 kills | 2 s | focused champion |
| Hunt | XP of other champions | `team[].xp/level` | derived | | 2 s | difference over time |
| Hunt | damage dealt/taken by source, potions, drops | `claim.outcome` | verified_live | `q\|physical: 1545` | 2 s | focused champion |
| Hunt | offline report | `claim.trips` | pending_verification | | | only `null` observed |
| Goals | missions | `/api/missions` | verified_live | `{kind, metric, target, progress}` | load | |
| Economy | sell value | `inventory[].sellValue` | verified_live | `245` | load | |
| Economy | market prices | — | unavailable | | | out of V1 |

## Formulas confirmed against live data

| Rule (wiki) | Live value | Computed |
|---|---|---|
| quality C on attack speed uses √0.82 | dagger C `0.0905538…` | `0.10 × √0.82 = 0.0905538…` |
| quality C is linear on AD | long sword C `8.2` | `10 × 0.82` |
| gem value = max × (2/3 + 1/3 × pct) | 54 % AD gem `0.677333…` | `0.8 × (2/3 + 0.54/3)` |
| talent points = 2 + 1/level, none at level 6 | level 17 → 17 | `2 + 16 − 1` |
