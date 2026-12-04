# coup-app (GPUI, Windows first)
Home + Lobby screens matching `design/reference/Home.html` / `Lobby.html`. **Never compiled** (no Rust toolchain was available) and no tests were run.

## Build
Windows 10/11, Rust stable (MSVC) + Visual Studio Build Tools. `cd app && cargo run`. Assets are read at runtime from `../assets` (override: `COUP_ASSETS`).
First build resolves GPUI from Zed's git: commit `Cargo.lock` to pin it.

## Done
Theme tokens (dark/light, uniform 1600x900 scaling), shared components (`ui.rs`), Home (with basic text fields), Lobby (working stepper/toggles), **Table screen + challenge pop-up** (`table.rs`, rendered from a hard-coded `TableVm`). Flow: Home -> create/join -> Lobby -> start -> Table (pop-up closes on either button). No way back from the Table yet.

## Not done / stubs (marked TODO in code)
- Text fields are minimal (typing + backspace only): no IME, selection, paste, arrow keys; Arabic input unverified.
- Real QR, light-theme switch, network/rooms. Next: `coup-presenter` (GameView+events -> `TableVm`), local game vs bots (`coup_core` + `bot::decide`), remaining pop-ups (target, lose card, exchange, game over). Animations later.
- Home card fan is a baked PNG (`assets/ui/fan.png`). Table: tile saturation (45% when out) not available, opacity only.
- Radial background gradients: linear only.

## Spike checklist (run first, per DESIGN_SPEC section 7)
1. Arabic shaping + bidi with Cairo, incl. mixed text ("A B C D 1 2", "4 / 6", "+ زيد صاحب"). If mirrored/unjoined, GPUI is not viable for Arabic: stop and report.
2. PNG decode works (cards were converted to `assets/cards_png`); webp not relied on. 3. `cursor_pointer`, borders, dashed borders, shadows render as in the mockup.
4. SVG icons tint with `text_color`. 5. `flex_row_reverse` gives correct RTL order; 6. DPI scale + resize.

## If it does not compile
The GPUI API changes often. Likely spots: `Application::new()` (older: `App::new()`), `Render::render` signature, `cx.listener` closure args, `border_dashed`, `Background`/`linear_gradient` helpers, `text_system().add_fonts`, `AssetSource` trait. Fix to the pinned commit's examples (`crates/gpui/examples`).
