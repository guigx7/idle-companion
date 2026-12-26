# Adding a game

A working minimal example is `CookieIdle` in `crates/service/tests/service.rs`.

1. **Rules.** Create `crates/games/<game>` and implement `GamePlugin`:
   - `descriptor` and `capabilities` (they drive the navigation);
   - `validate_snapshot`: untrusted sections in, normalised sections and sessions out;
   - `recommend`: pure function of `AdvisorContext`;
   - optionally `view`, `coverage`, `knowledge_provider`, `demo_snapshots`.
2. **Register** it in `apps/desktop/src-tauri/src/main.rs` and `apps/native-host/src/main.rs`.
3. **Screens.** Add `apps/desktop/src/games/<game>` and an entry in `games/registry.ts`. Screens you do not provide show "não tem esta tela".
4. **Data source.** If the game runs in a browser, add its page to the extension manifest with its own allowlist. Otherwise import works from the start.
5. **Types.** Mark view models with `#[ts(export)]` and run `pnpm contracts`.

No change is needed in `core`, `storage`, `sync`, `advisor`, `service` or another game.

Before writing rules, record what is really readable, as in `docs/legends-idle/integration-discovery.md`.
