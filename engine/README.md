# coup-engine

Rules engine for the Coup remake (Rust + GPUI on Windows, iOS, Android, cross-play),
extracted from the `word-impostor` JS project.

> **Status: written, not compiled, no tests run.** This sandbox has no Rust toolchain
> and you asked for no tests. Expect a few compile fixes on the first `cargo check`
> (I desk-checked borrows/types and bracket balance, nothing more). The riskiest parts
> are `engine.rs` borrow patterns and the serde attributes (`rename_all_fields` needs
> serde ≥ 1.0.185).

## Layout

```
crates/coup-core/       the engine (no I/O, no UI, no clock, no global RNG)
  src/types.rs          Role, Action, GameState, Phase, Command, Event, errors (serde)
  src/rules.rs          claim/block tables, thresholds, role selection, action menu
  src/engine.rs         the state machine: GameState::new / apply / tick
  src/view.rs           redacted per-player GameView (what clients receive)
  src/bot.rs            AI seats (ported weights/probabilities) as a pure decide()
  src/rng.rs            Rng trait + SplitMix64 + unbiased shuffle
data/content.tn.json    role names/descriptions, action help, asset paths (Tunisian Arabic)
data/bot-names.tn.json  the 16 bot names
docs/RULES.md           full rules as implemented + every deviation from the JS
```

## Why this shape

The original is **client-authoritative**: every browser downloads the whole room state
(deck and all hands included), mutates it, and writes it back to Supabase with an
optimistic revision check; the *host's* browser runs timers and bots. That can't be
cross-play safe (anyone can read hands / forge state) and falls over when the host
backgrounds the app, which is routine on iOS/Android.

So the engine is a pure state machine you run on **one server**:

```
client ──Command(JSON)──► server: state.apply(player, cmd, Some(phase_id), now, rng)
                                   └─► Vec<Event>   (broadcast to room)
client ◄─GameView(JSON)── server: state.view_for(Some(player))   (per player)
                          server: state.tick(now, rng)           (timer, ~every 250 ms)
                          server: bot::decide(state, bot_id, rng) (+ suggested_delay_ms)
```

Every client (GPUI desktop, iOS, Android) is then just a renderer of `GameView` +
`Event`s that sends `Command`s. Because they all speak the same JSON, cross-play is free.

## Usage sketch

```rust
use coup_core::*;

let mut rng = SplitMix64::new(seed); // server: wrap a CSPRNG in the `Rng` trait instead
let now = now_ms();
let mut game = GameState::new(
    vec![
        NewPlayer { id: "a".into(), name: "حمادي".into(), is_bot: false },
        NewPlayer { id: "b".into(), name: "فوزية".into(), is_bot: true },
    ],
    Config::default(),
    now,
    &mut rng,
)?;

// A player acts (reject stale clicks by passing the phase id the client saw):
let events = game.apply(
    "a",
    Command::TakeAction { action: Action::Tax, target: None, tax_role: None },
    Some(game.phase_id),
    now_ms(),
    &mut rng,
)?;

// Per-player redacted state for the wire:
let json = serde_json::to_string(&game.view_for(Some("a")))?;

// Timers + bots, on the server loop:
let events = game.tick(now_ms(), &mut rng);
for bot in game.waiting_on().iter().filter(|id| game.player(id).map_or(false, |p| p.is_bot)) {
    if let Some(cmd) = bot::decide(&game, bot, &mut rng) { /* schedule after suggested_delay_ms */ }
}
```

For buttons, `game.action_menu(player_id)` returns each available action with
`enabled` / `reason` (not your turn, must coup, can't afford, can't afford customs tax...).

## Platform notes

- **Windows (GPUI):** depend on `coup-core` directly if you want a local/vs-bot mode with no
  server; otherwise it only needs the wire types (`Command`, `GameView`, `Event`).
- **iOS / Android:** either reuse the same Rust crate through UniFFI/`cargo-ndk` for
  offline vs-bot play, or just implement the wire protocol. Keep one server as the only
  place that mutates state.
- **Server:** one task per room owning a `GameState`; a WebSocket per player. `apply` is
  atomic (works on a clone) and returns `Err` without side effects, so you can forward
  rejects to the client as-is (`CoupError` serializes as `{"code": "...", ...}`).
- **Persistence/reconnect:** `GameState` is serde-serializable; store it per room and send
  `view_for` on reconnect. Use `revision`/`phase_id` for client sync.
- **Localization:** the engine emits structured `Event`s, not strings. The Tunisian
  flavor lines (`funCaughtBluff`, `_onlineCoupCaught`, ...) and the original log
  sentences were not ported; build them client-side from events + `data/content.tn.json`.

## Not extracted (out of scope of "Coup logic")

Lobby/rooms/friends/auth (`assets/js/net/*`, `online.js`, `SUPABASE_SETUP.sql`), voice chat,
sounds, the HTML/CSS UI, and the other games in the zip (Chkobba, Impostor, Spyfall,
Thief). I only read the Coup files and the registry entry; I did not read the lobby/auth
code, so I can't say how rooms map to your future matchmaking.

## Assets

Not copied (≈ 40 MB, already in your zip). `data/content.tn.json` lists the paths per role
(avatar, 512 portrait, horizontal strip, full card) and per action (background image).
Note two quirks in the original tree: `*_horizontal.webp` and the action backgrounds live
in `assets/assets/images/`, and the original action-background map used lowercase file
names (`inquireexchange`) that don't match the actual files (`inquireExchange.webp`).
