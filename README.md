# Coup - native Windows app (Rust + GPUI): hand-off package

Goal: rebuild the legacy browser game "Coup" (Tunisian-Arabic card game, `word-impostor` repo) as a native Windows app with Rust + GPUI,
Arabic/RTL, light + dark theme, a much better UI with animations. Cross-platform play (iOS/Android) is a LATER phase; build the Windows app first,
playable locally against bots before any networking.

## What is here
| Path | What |
|---|---|
| `engine/` | `coup-core` Rust crate: complete rules as a pure state machine (commands in, redacted per-player `GameView` + events out, `tick()` for timers, `bot::decide()`), `docs/RULES.md` (rules + the 12 original bugs that were fixed + behaviours kept), `data/content.tn.json` (roles/actions in Tunisian Arabic + asset paths). **Never compiled, no tests run** - expect compile fixes (borrow patterns in `engine.rs`, serde attrs need serde >= 1.0.185). |
| `design/DESIGN_SPEC.md` | **Start here for the UI.** Layout, tokens, component metrics, pop-ups, what is not designed yet, GPUI risks. |
| `design/reference/*.html` | Approved mockups (light table, dark table + challenge pop-up, pop-up gallery) + NEW, not yet approved: `Home.html`, `Lobby.html` (see DESIGN_SPEC section 8). Static HTML for measuring; they are not the implementation. |
| `design/tokens.json`, `design/strings.ar-tn.json` | Colours/radii/fonts and UI copy (Tunisian). |
| `design/ANIMATIONS_AND_PROMPTS.md` | Event -> animation cue catalogue, phase -> prompt mapping, presenter architecture (parts superseded, see its banner). |
| `app/` | **GPUI app (started)**: `coup-app` crate with Home + Lobby. Uncompiled; see `app/README.md` (stubs, spike checklist, likely compile fixes). |
| `assets/` | Card art for all 12 roles, action art, NEW card back + mascot PNGs, logo. See `assets/ASSETS.md`. |

## Decisions already made (do not reopen without asking the client)
- Windows first, GPUI, Rust. Server-authoritative design: the engine is the only place rules live; the UI only renders `GameView` and sends `Command`s.
- Look = client's "Moodpress" reference; Arabic Tunisian dialect copied from the old app; dark theme uses the old app's greens (no purple).
- Layout = client's wireframe (mirrored for RTL): your cards + actions on the leading column; turn/deck/bank/pills on top; other players in a 2x2 tile grid.
- Every opponent's two cards are shown large; a lost card shows its real face greyed out with a "طاحت" tag.
- Card back = minimal coral mascot design (`assets/backs/cardback.png`).
- Do not copy legacy JS code; use the legacy repo only to read behaviour. Rules are already extracted into `engine/`.

## Suggested order
1. **Spikes (1 day)**: Arabic shaping/bidi + Lalezar/Cairo, webp/PNG loading, gradients, shadows, font embedding (see DESIGN_SPEC section 7). Report before building on GPUI.
2. `cargo check` the engine, fix compile errors, then write the tests the client skipped (replay a scripted game incl. challenge, block, exchange, elimination).
3. `coup-presenter` crate: `(GameView, Events) -> Scene + Prompt + CueQueue` (toolkit-agnostic).
4. Static table that matches `reference/Table-light.html` with a hard-coded `GameView`; then dark theme switch.
5. Wire to the engine locally: you vs bots (`bot::decide`) with the real pop-ups (Response, target, Loss, Exchange, GameOver).
6. Animations (coin transfers, card flips/loss, challenge) per the catalogue.
7. Remaining pop-ups and screens listed as "not designed" - get client approval of mockups before building them.
8. Server + WebSocket + lobby (later), then mobile.

## Honest status
- Engine: uncompiled, untested. Mockups: never rendered/checked by the author, and they use CSS effects (backdrop blur, radial gradients) that GPUI does not match exactly.
- 'new' Arabic strings (see `strings.ar-tn.json`) were written by an AI and need native review.
- Lobby, home, result, role-book, extra roles' pop-ups, hover/focus states and 5-6 player layouts are not designed.
