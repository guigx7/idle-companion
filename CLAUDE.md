# Idle Companion

Local-first Tauri 2 companion for idle games. UI in PT-BR; code, commits and internal docs in English.

## Rules
- Read-only towards games: never send requests, click, automate or modify traffic.
- Never show invented data as real. Unknown stays unknown (`None` → "não lido"). Demo data has its own profile and label.
- Nothing game-specific outside `crates/games/<game>`, `apps/desktop/src/games/<game>` and the extension's `sanitize.ts`.
- Rules and formulas cite their source page. Unquantified effects are listed, never guessed.
- New observed fields go through the allowlist in `apps/browser-extension/src/sanitize.ts` first.
- Never commit wiki content, real account data or secrets. Fixtures are synthetic.

## Layout
- `crates/core` contracts · `storage` SQLite · `sync` untrusted input · `knowledge` crawler · `advisor` pipeline · `service` everything the UI can ask
- `crates/games/legends-idle` rules, normaliser, advisors, views
- `apps/native-host` browser bridge · `apps/browser-extension` · `apps/desktop` (React + `src-tauri`)
- `packages/game-contracts` generated types: run `pnpm contracts` after changing a `#[ts(export)]` type

## Commands
- `cargo test --workspace`, `pnpm test`, `pnpm lint`, `pnpm typecheck`
- `pnpm dev`, `pnpm dev:web`, `pnpm bundle`
- Real wiki parser check: `IDLE_WIKI_PAGES=<folder with saved pages> cargo test -p game-legends-idle real_wiki`

## Pitfalls
- `Request` is an enum shared with the UI: add the response type to `Responses` in `lib/api.ts`.
- The extension id is pinned by `key` in its manifest and must match `EXTENSION_ID` in the native host.
- Bump `state::SCHEMA` and `SCHEMA_VERSION` together when the bridge format changes.
