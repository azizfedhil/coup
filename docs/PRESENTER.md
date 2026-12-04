# Coup presenter (`crates/coup-presenter`)

A toolkit-neutral layer between the redacted `ClientState` (from `coup-net`) and a renderer.
It has no GPUI types. **Rule: the renderer never decides game rules.** It draws a `TableVm`,
and reports taps as `UiAction`. Which actions are enabled, which sheet is open, which buttons it
has and what command each means are all decided here, from `ClientState.snapshot.view` only.

## API

```rust
Presenter::new()
Presenter::present(&mut self, &ClientState, now_ms) -> Option<TableVm>   // None unless Conn::InGame
Presenter::ui(&mut self, UiAction, &ClientState)    -> Option<Command>   // Some = send it to the host
Presenter::nav(&self, &UiAction, &ClientState)      -> Option<Nav>       // Game Over buttons
Presenter::feed_events(&mut self, Vec<NumberedEvent>, &GameView)         // event strip
Presenter::show_reject(&mut self, RejectCode, now_ms)                    // toast
```

Files: `vm.rs` (view-model), `input.rs` (`UiAction`, selection state), `present.rs` (table VM +
`UiAction` → `Command`), `prompts.rs` (one builder per sheet), `events.rs` (event strip lines),
`strings.rs` (copy, `// REVIEW` = invented), `content.rs` (role/action names), `common.rs`.

## `TableVm`

`hand`, `my_coins`, `i_am_out`, `turn` (name, hue, timer label/text, fraction), `deck`, `bank`,
`pills`, `seats` (opponents in turn order after me), `event`, `banner` + `banner_timer`, `actions`
(the grid), `prompt` (the open sheet), `toast`. Hues are **indexes** (seat position mod 5), mapped to
colours by the app. The countdown fraction uses the first `remaining_ms` seen for each `phase_id`
as its baseline (the client does not know the total).

A `PromptVm` has `kind`, `title`, `context`, `role` (big card) or `glyph` (big text such as `+2`),
`hue`, `countdown`, `items`, `progress` (pass chips), `buttons`, `step`. Every item carries the
`UiAction` its tap means; every button has a `row` so Challenge and Pass share a line.
`Button(n)` addresses `buttons[n]`, and is resolved against the same builder that produced the VM,
so what the user sees and what is sent cannot drift apart.

## `UiAction`

`ChooseAction(Action)`, `PickPlayer(PlayerId)`, `PickRole(Role)`, `ToggleCard(usize)`,
`Button(usize)`, `Confirm`, `Cancel`. Selection lives in the presenter and is cleared whenever
`phase_id` changes or the turn passes. A rejected command keeps the sheet and selection open.

## Phase → sheet → command

| Phase | Sheet for me when | Buttons (in order) | Command |
|---|---|---|---|
| `AwaitingAction` | I am turn player and picked a targeted action / Tax Assignment | Continue, Cancel | `TakeAction{action, target / tax_role}` (no-target actions send at once) |
| `Response` | I am in `waiting_on` | Challenge (only if there is a claim *or a block* to challenge), block chips (`you_can_block`), Deflect (`you_can_deflect`), Pass | `Challenge` / `ChallengeBlock` (Block stage), `Block{role}`, Deflect → target sheet → `Deflect{target}`, `Pass` |
| `Loss` | `player == me` | Lose this (needs an explicit pick) | `ChooseLoss{card_index}` (index in the full hand) |
| `Exchange` | `player == me` | Continue (needs exactly `keep`) | `ChooseExchange{pool_indices}` |
| `EstateClaim` | in `waiting_on`, not the eliminated player | Claim, No objection | `EstateClaim{claim}` |
| `ReactiveTax` | in `waiting_on`, not claimed, not the payer | Claim, No | `ReactiveTax{claim}` |
| `Inspect` | `actor == me` | Leave, Swap | `InspectDecision{force_swap}` |
| `JesterSwap` | `actor == me` | step 1: Continue · step 2: Continue, Back | `JesterSwap{keep_temp, replace_hand_index}` |
| `SocialistShare` opponents | I still have to choose | coin button; cards are tap-to-give items | `SocialistGive{Coin | Card{hand_index}}` |
| `SocialistShare` actor | `actor == me` | Continue (needs `must_keep`) | `SocialistKeep{pool_ids}` |
| `GameOver` | always | New game, Home | none (`Presenter::nav`) |

Everything else shows no sheet, only the banner `نستناو …` with the countdown. An eliminated
player gets no sheets (except Game Over), the banner `خرجت من الطرح`, and the game keeps running.
