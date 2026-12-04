# Stage 0 audit

## Environment

- Rust: `rustc 1.100.1 (20ddd0171 2026-11-25)`
- Cargo: `cargo 1.100.1 (3acc79c0c 2026-11-05)`
- GPUI: manifest pin `a36d485`; the lockfile resolves this to `a36d4850f3c087bfef8a3552e2e15d72d97efdf4`.
- `cargo tree -i tokio` (from `app/`, before consolidation): no matching package in the default Windows target tree; Cargo printed “nothing to print.”
- `cargo tree -i rustls`: not present; Cargo reported that the package ID did not match.
- `cargo tree -i reqwest`: not present; Cargo reported that the package ID did not match.
- `cargo check --workspace`: passed. Warnings were left as instructed: `Theme::light`, `ui::field`, and `ui::card_img` are unused; the new `coup-net` and its required `coup-core` dependencies are not used yet.
- `cargo run -p coup-app`: launched. Home rendered with the Cairo font, Arabic text, icons, avatars, and card art. Clicking Create opened Lobby. The Start control was outside the visible frame, including after maximizing; scrolling did not reveal it. The Table transition therefore could not be checked manually in this stage.
- No tests were run and no test code was added.

## Differences from the snapshot

- Before Stage 0 there was no root `Cargo.toml`; `engine/Cargo.toml` was a nested workspace containing only `crates/coup-core`. The app was a standalone package with `app/Cargo.lock`. There were no `.gitignore` or root `docs/` directory.
- The expected packages and GPUI pin are present: `coup-app` has the `coup` binary, the engine is at `engine/crates/coup-core`, and the app pins GPUI to `a36d485`.
- The app already has Home, Lobby, and Table screens. `table.rs` contains a full static table layout and challenge sheet, but `main.rs` initializes it with `table::demo()`. It is not connected to `GameView` or the engine. The Home → Lobby navigation is wired; the Lobby Start callback switches to this demo Table and opens its challenge sheet.
- The app source modules are `arabic_forms.rs`, `assets.rs`, `home.rs`, `lobby.rs`, `main.rs`, `rtl.rs`, `table.rs`, `textfield.rs`, `theme.rs`, and `ui.rs`. Supporting content also exists in `design/`, `assets/`, `engine/data/` (`content.tn.json`, `bot-names.tn.json`), and `engine/docs/RULES.md`.
- The README files still describe the engine and app as never compiled and say no Rust toolchain was available. That status is stale in this workspace: the installed toolchain passes the workspace check and the app launches.
- An `app/target` directory existed and occupied 4,997,651,063 bytes. It was removed as requested. The new root `target/` is ignored by `.gitignore`.
- The engine API matches the requested signatures; details are in “Engine API check.”
- There is no `.git` directory, so no commit could be made. The pre-change source was checkpointed at `checkpoint/pre-netcode-baseline.zip` (build output excluded).
- The old JavaScript repository and `assets/js/net/sync.js` are not present. The legacy decisions below are recorded from the supplied Stage 0 instructions and were not independently checked against the JS source.

## Engine API check

| Item | Real code | Result |
|---|---|---|
| `GameState::new` | `new<R: Rng + ?Sized>(players: Vec<NewPlayer>, config: Config, now_ms: u64, rng: &mut R) -> Result<GameState, CoupError>` | Matches |
| `apply` | `apply<R: Rng + ?Sized>(&mut self, player: &str, cmd: Command, expected_phase: Option<u64>, now_ms: u64, rng: &mut R) -> Result<Vec<Event>, CoupError>` | Matches |
| `tick` | `tick<R: Rng + ?Sized>(&mut self, now_ms: u64, rng: &mut R) -> Vec<Event>` | Matches |
| `view_for` | `view_for(&self, viewer: Option<&str>) -> GameView` | Matches |
| Bot choice | `bot::decide(&GameState, me: &str, rng: &mut R) -> Option<Command>` | Matches |
| Bot delay | `bot::suggested_delay_ms(&mut R, &GameState) -> u64` | Present; returns milliseconds |
| Player count | `MIN_PLAYERS = 2`, `MAX_PLAYERS = 6` in `rules.rs` | Matches |
| `Config` | `extended_mode`, `action_seconds`, `response_seconds`, `decision_seconds`, `fixed_roles` | Matches |
| Serde | `GameState` and `Command` derive serde behind the `serde` feature; `coup-core` enables that feature by default. | Matches |

`GameView` owns its string data. The current `TableVm` instead stores many `&'static str` fields, so the planned Table wiring will need to convert the engine view values into owned strings.

## Dummy table

This inventory covers the app’s TODO/demo markers, screen-only handlers, hard-coded lobby/game data, and visible controls without functional handlers.

| Where | Control or code | Today | Decision | Stage |
|---|---|---|---|---|
| Home | Play vs AI | Starts `HostedRoom::quick_game` with the Home name (or `أنا`) and three bots; enters the connected Table. | Start a local quick game with the player and three bots. | Resolved in 2 |
| Home | Guide | No click handler. | In-app role guide built from `content.tn.json`. | 6 |
| Home | Settings | No click handler. | Settings screen for theme, name, and default turn time. | 6 |
| Home | Create room | Only changes the screen to Lobby. | Create a room with a real code. | 4 |
| Home | Join button and code field | Join only opens Lobby; the entered code is ignored. | Join by code and show not-found, started, and full errors. | 4 |
| Home | Name field | Local text entry only; name is not saved or used. | Save as local identity and require it to create or join. | 4 |
| Home | “متصل” chip | Static label. | Show actual connection state. | 3 |
| Home | Friends strip and “+ زيد صاحب” | Three hard-coded names; add-friend control has no handler. | Remove the strip; friends require accounts. | 6 |
| Lobby | Room code | `CODE` is the constant `K7MQ4X`. | Show the real room code. | 4 |
| Lobby | QR box | Placeholder QR icon and label. | Draw a real QR for `coup://join/CODE` as a grid. | 4 |
| Lobby | Share and Copy | Buttons have no handlers. | Copy code only; Share copies Arabic invite text. Both use the clipboard. | 4 |
| Lobby | “Invite a friend” chips | Hard-coded names; no handlers. | Remove. | 4 |
| Lobby | Player grid | `PLAYERS` is a four-entry constant (host, two online names, one offline name); two seats are drawn empty. | Render the live roster. | 4 |
| Lobby | Mic and kick icons | Drawn on tiles with no handlers. | Remove mic; host can kick. | 4 |
| Lobby | Turn stepper, AI toggle, Extended toggle | Handlers only change `LobbyState` in memory. | Host-owned and synced; read-only for guests. | 4 |
| Lobby | Start | Temporarily starts a bot-filled local game using the Lobby turn time and Extended setting. | Replace with the real room start. | Stage 2 temporary; Stage 4 |
| Lobby | Leave | Only returns to Home. | Leave the room; host leaving closes it. | 4 |
| Lobby | Host status | `is_host` is hard-coded `true`. | Read from room state. | 4 |
| Table | Whole screen | `GameSession` owns the local host/client room, monotonic clock, presenter, and cancellable polling task. `TableVm` is built from the local `ClientState`; the renderer reads no engine state. | Render the live local game with owned values. | Resolved in 2 |
| Table | Action buttons | Enabled actions map through `Presenter::ui` to engine commands sent through `HostedRoom`. | Send engine `Command`s. | Resolved in 2 |
| Table | Challenge popup | Response, target, loss, and Game Over sheets are connected to presenter actions. The leave control confirms before closing the room and dropping its timer. | Send the appropriate command and navigate after GameOver. | Resolved in 2 |
| Text fields | Name and room code | Click to focus, typing and backspace only. No paste, caret movement, arrow keys, selection, or Enter submission. | Add paste, caret keys, and Enter-to-submit. | 4 |
| Theme | `Theme::light()` | Implemented but unused; app starts with `Theme::dark()`. | Add a settings toggle. | 6 |

Other fixed presentation constants include the five avatar hues, Arabic presentation forms and ligatures, and the Lobby’s initial values (`turn_min = 2`, `vs_ai = false`, `extended = true`). These are display or initial-state data, not additional room behavior.

## Legacy table

| Old behaviour | Decision |
|---|---|
| 6-char room code from `ABCDEFGHJKLMNPQRSTUVWXYZ23456789` | keep |
| Whole game state, including all hands, in a public `rooms` row, with optimistic revision writes | drop; replaced by the host session |
| Timers from the `get_server_time` RPC plus a clock offset | drop; the host owns timers and sends remaining time |
| Rejoin by matching the player's name | drop, because anyone could take a seat by typing a name; identity is a local player id plus a seat token |
| Remember last name and room | keep the name; the last room is used for reconnect in Stage 5 |
| Host leaving deletes the room | keep for an explicit leave |
| vs-AI toggle fills bots up to 2 players | changed: bots fill empty seats up to 4 total, never beyond |
| Min players 2 (1 with AI toggle) | keep, within the engine's 2–6 |
| Voice, reactions, friends, OAuth login, stats | not part of this task |

## Surprises

- The app’s Home → Lobby path works and assets load from the existing app-relative asset directory. The Lobby displays static demo data as expected.
- The Lobby’s six one-column seat tiles push its settings and Start controls below the visible frame at both the initial window size and maximized size. Scrolling has no effect. Stage 0 disallows UI edits, so the Table transition could not be manually verified; the source callback still points to the existing demo Table.
- Cargo’s first check removed the original lockfile’s UTF-8 BOM. It was restored. Comparing against the checkpoint now shows only the `coup-net` dependency edge and the new `coup-net` package entry; the GPUI source remains at `a36d485`.
- Source checks found no `unsafe`, `todo!`, or `unimplemented!`. The only `expect`/`unwrap` calls are the existing Cairo-font load and window-open startup calls in `app/src/main.rs`.
- No application source or UI files were changed in Stage 0.

## Stage 2 results

**Status: implemented, not yet compiled or played.** The environment this stage was finished in had
no Rust toolchain and no network, so `cargo check --workspace` and the manual play check could not be
run. Both must be done by hand before this stage is accepted; see `Needs verification` below.

What exists: `coup-presenter` (VM, input, per-phase sheets), the `GameView` additions in
`coup-core` (Milestone 1, unchanged and re-checked against `cmd_deflect`), the `GameSession` driver
(one ~100 ms GPUI task, dropped with the session), Home "Play vs AI", Lobby Start (temporary, marked
`STAGE 4`), the Table and every sheet in the phase → command table, the leave confirmation, Game Over
navigation, the toast, and `docs/PRESENTER.md`.

### Bugs found in the first Stage 2 attempt and fixed

1. **Block stage had no Challenge button when the original action had no claim** (Foreign Aid blocked
   by Duke): the sheet gated Challenge on `Pending::claim`, which at `Stage::Block` still holds the
   *original* action's claim. Now the Block stage is challengeable whenever a block exists.
2. Loss/Exchange single-pick: choosing another card did nothing until the first was un-selected.
3. A meaningless "Cancel" on the Loss sheet; Exchange had one too.
4. Button order was computed twice (once for the VM, once for presses), so they could drift apart;
   now one builder produces the VM and the action list together.
5. Table: seat cards were 118x173 instead of the approved 156x229; the action grid overflowed with
   expansion roles; the waiting banner pushed the layout; the whole `ClientState` was cloned every frame.
6. Arabic wrapped by GPUI reads in the wrong line order (`tx` returns a *visual* string); all
   multi-line text is now split into logical lines first (`ui::wrap_lines`).
7. Home/Lobby error text skipped `tx`, so Arabic errors were scrambled.
8. Game Over navigation inspected engine phases in the app; the presenter now answers it (`nav`).

No bug was found in `coup-net` or `coup-core` by reading; none was changed.

### Needs verification (could not be done here)

- `cargo check --workspace` (GPUI calls first used in this stage: `cx.spawn(async move |this, cx| ..)`,
  `Img::grayscale`, `Styled::whitespace_nowrap`, `("id", usize)` element ids).
- The manual play check from the Stage 2 brief, items 1-10.
