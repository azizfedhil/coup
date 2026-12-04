> **Status for the Windows/GPUI hand-off:** sections 5 (phase -> prompt), 6 (animation catalogue), 7 (text/RTL) and 2 (presenter architecture) are still valid.
> Sections 1, 3 and 4 and the mockup/colour description at the top are **superseded** by `DESIGN_SPEC.md` (the Windows layout, Moodpress look, Arabic, light/dark).
> Mobile is out of scope for now.

# Coup native UI — design spec

Mockups: mobile table, challenge window and desktop table (see the shared canvas).
They use placeholder card faces; the real art (`data/content.tn.json` → `fullCard`,
`portrait512`) replaces them. Look: night-navy table, brass/gold = "your turn / money",
terracotta = danger/challenge, teal = safe. Arabic-first (Tunisian), RTL.

## 1. Decision you must make first: how the UI gets onto iOS/Android

GPUI has **no official iOS/Android support**. As of Nov 2026 the only route is the
community `gpui-mobile` platform layer (iOS Metal, Android Vulkan/GL). Its README calls
itself early-stage, the 0.1.0 crate on crates.io is a stub that points at the GitHub repo,
it needs unpublished Zed crates via git, and the repo ships GPL/AGPL/Apache license files
(check which applies before shipping a closed-source app). GPUI itself is also pinned to
the Zed git repo, not a stable release.

| Option | UI code | Risk |
|---|---|---|
| A. GPUI everywhere (+ gpui-mobile) | 1 Rust UI | highest: unproven mobile, IME/RTL/text unknowns, licensing, app-store pipeline all DIY |
| B. GPUI on Windows only; SwiftUI + Jetpack Compose on mobile, all calling `coup-core`/protocol | 3 UIs | most polish per platform, 3x UI work; animation spec below is shared |
| C. Another cross-platform Rust-friendly toolkit | 1 UI | not evaluated by me; compare before choosing |

Nothing below depends on the choice: the **presenter** layer is toolkit-agnostic.

## 2. Architecture

```
coup-core        rules (done)
coup-presenter   NEW, toolkit-agnostic: (GameView, Events) -> Scene + CueQueue + Prompt
renderer         GPUI / SwiftUI / Compose: draws Scene, plays Cues, sends Commands
```
The presenter owns *everything that isn't pixels*: seat layout, which prompt to show,
countdown values, and the animation cue queue. Renderers stay thin and every platform
animates identically.

## 3. Screens
1. **Home** – Play online / vs bots / How to play (existing `how-to-play.txt` as illustrated cards).
2. **Lobby** – room code + QR, seats filling with avatars, bot toggle, "extended mode" switch.
3. **Table** – the game (below).
4. **Result** – winner card slam, reveal all hands, rematch.
5. **Role book** – swipeable role cards (art + attack/defense), filtered to the roles in this game.

## 4. Table layout
- **Portrait phone:** top bar (bank, deck, turn ring) · opponent seats row (scroll if >3) ·
  event banner · your two cards · action grid. Thumb zone = actions and Challenge.
- **Desktop/landscape:** oval table, seats around it, deck + event in centre, hand + actions
  docked at the bottom, collapsible log on the side.
- Your seat is always bottom; others in turn order. Active seat gets the gold ring.
- Tap an opponent = their public info sheet (lost cards, coins, claim history this game).
- Cards: face-down for others, face-up for you with a one-tap "hide" for screen-sharing.

## 5. Phase → prompt (driven by `GameView.phase` / `waiting_on`)
| Phase | You see |
|---|---|
| AwaitingAction (your turn) | Action grid from `action_menu`; disabled ones show the `reason`; at 10+ coins only Coup is lit |
| AwaitingAction (not you) | Seat ring + "دور X"; your actions greyed |
| Response | Bottom sheet: claim card big, **Challenge** (red, largest), Block chips (`block_roles`, only if `may_block`), Pass; pass-progress chips; countdown bar |
| Response, you are target of assassination with Contessa | extra **Deflect (2)** → target picker |
| Loss | Your two cards rise; tap the one to lose |
| Exchange | Pool fans out (hand cards vs deck cards tagged); tap `keep` cards; confirm |
| EstateClaim / ReactiveTax | Compact toast with Claim / Pass (first claim wins) |
| Inspect / JesterSwap / SocialistShare | Private sheets: revealed card, two temps, coin-or-card picker, pool picker |
| Waiting on others | Never a blank screen: "نستناو X" + their countdown |

Rule: a **Response sheet never covers your own cards** and every destructive choice is a
single tap on a large target (>=56 px), no confirm dialogs except Exchange/Socialist.

## 6. Animation catalog (event → cue)
Cues are queued from `Event`s. Durations are starting points to tune.

| Event | Cue | ms |
|---|---|---|
| TurnStarted | seat ring sweeps in; your turn: soft haptic + bell | 350 |
| ActionDeclared (claim) | role card lifts from the actor's seat to centre, glow pulse, claim line types in | 600 |
| CoinsMoved | coins arc (bezier, stagger 40 ms each) bank↔seat; counter ticks | 500-900 |
| CustomsTaxPaid | coins snap to officer with a short "tax stamp" | 400 |
| Challenged | red slash across the claim card, screen edge vignette | 300 |
| ChallengeFailed (claimant truthful) | card flips face-up, gold shine, shuffle-into-deck, new back slides in | 1100 |
| BluffCaught | card flips, cracks, desaturates | 1000 |
| BlockDeclared / BlockStands / BlockBroken | shield slides over the action; stands = locks, broken = shatters | 500 |
| CardLost | chosen card flips, tilts, drops to the lost row; haptic heavy for you | 900 |
| PlayerEliminated | seat greys out, last card burns away | 900 |
| CardsExchanged / Inspect / Jester / Socialist | cards fan, cross between seats face-down, settle | 700-1200 |
| DeflectDeclared / Accepted | red arrow arcs from you to the new target | 700 |
| TimedOut | ring flashes, auto-move cue | 300 |
| GameOver | winner card slams centre, confetti, others' hands flip | 1800 |

Sequencing rules
- Cues play **in order, one beat each**, but input is never blocked by animation: if a
  new `Event` batch arrives, queued cosmetic cues fast-forward (x2.5) so the table always
  catches up to the true state within ~1.5 s. The `GameView` is the truth; cues are sugar.
- A prompt for *you* appears as soon as its triggering cue reaches its midpoint, not at the end.
- Respect OS "reduce motion": replace arcs/flips with 120 ms fades.
- Sound: one short sting per cue family (coin, flip, slash, shield, lose); mutable.
- Bots: add `bot::suggested_delay_ms` thinking time and show a "..." chip on their seat.

## 7. Text and RTL
- Arabic copy (Tunisian) from `data/content.tn.json`; numbers/coins stay Latin digits.
- Needs a toolkit with correct shaping + RTL layout + emoji-free icons. Verify this
  **first** in whichever toolkit you pick (text with mixed AR/Latin like "Coup -7" is the
  usual breakage).
- The original UI's flavour lines and log sentences were not ported: generate from Events.

## 8. Suggested build order
1. `coup-presenter` crate (Scene, Prompt, CueQueue) + a headless replay of a recorded game.
2. Windows GPUI table with placeholder art: seats, hand, action grid, Response sheet.
3. Cue player for CoinsMoved / CardLost / Challenge first (the moments that sell the game).
4. WebSocket client + server room loop (see README), then lobby/QR.
5. Mobile shell per the option chosen in §1; spike RTL + touch + store pipeline *before*
   committing.
