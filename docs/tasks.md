# Implementation checklist

Legend: `[x]` done and verified · `[~]` partial · `[ ]` pending

## P0
- [x] Phase 0: integration discovery with a real account (passive, read-only)
- [ ] Core contracts and `GameRegistry`
- [ ] SQLite storage, migrations, retention, export/delete
- [ ] Knowledge sync (wiki crawler, atomic versions, coverage)
- [ ] Legends Idle normaliser and fixtures
- [ ] Formulas with documented examples
- [ ] Gear Advisor (global allocation)
- [ ] Talent Advisor
- [ ] Ornn Advisor
- [ ] Hunt / Progression Advisor
- [ ] Browser extension + native messaging host
- [ ] Desktop app: onboarding, dashboard, champions, inventory, builds, Ornn, hunts, knowledge, settings
- [ ] Extensibility test plugin
- [ ] README and docs

## P1
- [ ] Local search over knowledge (FTS5)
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
