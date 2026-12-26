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
- [~] Browser extension + native messaging host: each half tested (observer in jsdom, host binary over stdio); **not yet validated together in a real browser with a real account**
- [x] Desktop app: onboarding, dashboard, champions, inventory, builds, Ornn, hunts, knowledge, settings
- [x] Extensibility test plugin
- [x] README and docs

### Needs the player's account
- [ ] Load the extension and confirm the whole pipeline with real data
- [ ] Bank chest response, `locked` flag, refine level of bag items, `trips`, reasons in `ended`

### Needs other machines
- [ ] Windows and Linux builds (code paths exist, never run)

## P1
- [x] Local search over knowledge (FTS5)
- [ ] Optional LLM assistant
- [ ] System notifications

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
