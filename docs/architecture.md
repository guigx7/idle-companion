# Architecture

```text
game page ──fetch──► game server
   │ (copy of the response)
observer.ts  allowlist, pseudonym      page
   │ postMessage
bridge.ts    shape and origin checks   isolated world
   │ runtime message
background.ts queue, retry             service worker
   │ native messaging (stdio)
idle-companion-host ─► sync ─► plugin.validate_snapshot ─► storage (SQLite, WAL)
                                                              ▲
desktop app ─► service ─► advisor ─► plugin.recommend / view ─┘
```

## Boundaries
- **`GamePlugin`** (`crates/core`) is the only door to a game. The core knows sections, sessions, recommendations and capabilities; not items or champions.
- **`Service`** is the whole backend, free of Tauri. The shell, the tests and `pnpm dev:web` use the same `Request` enum.
- **Views** are read-only models computed in Rust. React holds no game rule and Zustand holds only interface state.

## Decisions

**Per-section JSON instead of one table per entity.** The spec suggested `li_*` tables. What the app needs is "the newest version of each part, with its own age", always read whole by the advisors. Rows keyed by `(profile, section)` give that, make out-of-order delivery trivial and let a second game exist without a migration. History that is queried (hunts, events, recommendations, knowledge) has real tables.

**Newest observation wins, per section.** Every event carries an id and a capture time. Replays are ignored; older data never overwrites newer data. Hunts are cumulative counters keyed by start time, so repeated reports never add up.

**`PRAGMA data_version` instead of a socket.** The bridge writes to the same database; the app reads one integer every 2 s and refetches when it changes. No port is open and data is kept while the app is closed.

**Observing instead of requesting.** `idle/claim` settles the hunt and `me` can move the session between tabs, so the extension never makes requests.

**Knowledge is replaced atomically.** A sync that misses one page is discarded and the previous version stays active. Content is never shipped with the app.

## Recommendation lifecycle
Ids derive from the content of the advice. The player's "done" and "dismissed" survive recalculation while the same advice is still produced; advice no longer produced becomes `outdated` and is removed after 7 days. The pipeline drops anything addressed to another profile, without steps or with invalid costs.

## Security
- Native host: accepts only the pinned extension id, 4 MiB per message, `live` source only, runs nothing it receives.
- Imports: whole file validated before the first write, stored as `import`, never into a demo profile.
- Webview: strict CSP, no remote content, two event permissions. `open_site` accepts only hosts declared by registered games.
- SQL uses bound parameters; search terms are quoted before reaching FTS5. Wiki text is rendered as text.

## Measured
Release build on an Apple M5, macOS 26.6.2, 2026-12-26, demo account with the full wiki ruleset.

| What | Value |
|---|---|
| App bundle | 16 MB |
| Memory, main process | 93 MB RSS |
| Memory, WebKit processes | 66 MB page, 31 MB GPU, 11 MB network |
| Idle CPU | 0.13 s of CPU time in 20 s (about 0.7 %) |
| Recommendations, all advisors | 8 to 11 ms |
| Other screens | under 1 ms; talent plan 22 ms (10 points), 42 ms (25 points) |
| Bridge, per message | 0.26 ms, 4.7 MB RSS |
| Knowledge sync | 34.8 s |

Startup time was not measured, only that the window was open within 8 s. Windows and Linux were not measured.

## Pictures

A plugin maps `kind/name` to an address through `KnowledgeProvider::picture_url`. `Service::picture` downloads each
file once (PNG, same host, one at a time) to the data folder, and the window reads it through the read-only
`picture://` scheme. A missing picture falls back to text. Game art is third-party content: it is never committed.

`components/` and `shell/` know nothing about a game. Each game module passes an `Art` object that draws the entities of
a recommendation.
