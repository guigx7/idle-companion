# Implementation checklist

Legend: `[x]` done and verified · `[~]` partial · `[ ]` pending

## P0
- [x] Phase 0: integration discovery with a real account (passive, read-only)
- [x] Core contracts and `GameRegistry`
- [x] SQLite storage, migrations, retention, export/delete
- [x] Knowledge sync (wiki crawler, atomic versions, coverage)
- [x] Legends Idle normaliser and fixtures
- [x] Formulas with documented examples
- [x] Gear Advisor (global allocation)
- [x] Talent Advisor
- [x] Ornn Advisor
- [x] Hunt / Progression Advisor
- [x] Browser extension + native messaging host
- [x] Desktop app: onboarding, dashboard, champions, inventory, builds, Ornn, hunts, knowledge, settings
- [x] Extensibility test plugin
- [x] README and docs

### Needs the player's account
- [x] Load the extension and confirm the whole pipeline with real data (2026-12-26, Chrome, 2 active champions: every observed section complete, no warnings)
- [x] Bank, materials, other champions' items and trees read when the bag opens (shapes verified on 2026-12-26)
- [x] Extension 0.2.0 in the player's Chrome
- [ ] Extension 0.2.1 (faster item updates): loads on the next Chrome start or manual reload
- [ ] Non-empty `materials.items` and bank `items`, `locked` flag, refine level of bag items, `trips`, reasons in `ended`

### Needs other machines
- [ ] Windows and Linux builds (code paths exist, never run)

## Redesign (2026-12-26)
- [x] Visual system after Vercel's guide: Geist, ink on paper, light/dark/system
- [x] Identity: app icon, extension icons and popup (hourglass, later replaced by the robot)
- [x] Game art (items, champions, skills, zones, stats) cached on the player's machine, never in the repo
- [x] Every screen rebuilt; no typing required except optional preferences
- [x] Command palette (Cmd/Ctrl K) over screens and knowledge
- [x] Checked with real and demo data, light and dark, down to 960 px

## P1
- [x] Local search over knowledge (FTS5)
- [ ] Optional LLM assistant
- [x] System notifications and menu bar icon (2026-12-28)
- [x] Worn items replayed in reading order; no gear advice from an old list (2026-12-28)
- [x] Refine only what stays; robot companion as mascot and icon (2026-12-28)

## Decisions
| Decision | Why |
|---|---|
| Extension observes responses instead of calling the API | Calls would mutate session state; see discovery doc |
| Native host writes to SQLite; app watches `PRAGMA data_version` | No open port or socket, and data survives the app being closed |
| Current state stored as versioned per-section JSON | Each section keeps its own age; games do not share a schema |
| Wiki content is synced on the user's machine, never shipped | No redistribution of third-party content |

## Risks
- The game has no published policy on companion tools: ask the developers.
- Response shapes are undocumented and can change; the normaliser degrades per section.
