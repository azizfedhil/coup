# Coup (Windows, GPUI) - visual spec

Source of truth = the approved mockups in `design/reference/*.html` (static HTML, open in a browser; fonts load from Google Fonts)
plus this file. Numbers below are logical px at a **1600x900** design size and match those files.
Design language comes from the client's reference ("Moodpress"): chunky display type, very large radii,
frosted-glass panels, pill chips, one loud accent, mascot face. Language: **Tunisian Arabic, RTL**. Light and dark themes.

## 1. Tokens
See `tokens.json` (colours, radii, fonts). Headings: **Lalezar** (400). Body/labels: **Cairo** 500/600/700.
Both are SIL OFL; download and embed them (not in this zip). Light theme = pastel gradient + magenta primary.
Dark theme = old app's greens/gold/danger red (no purple anywhere, client request).

## 2. Window layout (the client's wireframe, mirrored for RTL)
```
 RTL, so "first" column is on the RIGHT.
 [ right column 500px ]                  [ left column (flex) ]
 +----------------------+                +-----------------------------------------------+
 | YOUR CARDS + COINS   |                | TURN OF: <name> <timer>      | deck N | bank N |
 |  2 cards 200x294     |                | glance pills (wrap)                           |
 +----------------------+                | +-------------------------------------------+ |
 | ACTIONS (2-col grid) |                | | OTHER PLAYERS: 2x2 tiles + event strip    | |
 |                      |                | +-------------------------------------------+ |
 +----------------------+                +-----------------------------------------------+
```
Window padding 32, column gap 28. If the client wants the wireframe unmirrored (hand on the left), swap column order only.
Recommended scaling: lay out at 1600x900 and apply one uniform scale factor `min(w/1600, h/900)` to every px value;
fill leftover width with the players panel.

## 3. Components
**Panel** (glass): radius 44, padding 28 (hand) / 22x28 (actions) / 20 (players); 1.5px border (token), shadow token.
GPUI has no backdrop blur: use the translucent fill only (looks right on these backgrounds) - do not chase blur.

**Hand panel**: header = title "كوارطك" (Lalezar 34) + hint (Cairo 15/600 muted) + coin pill (see Pill). Cards 200x294 (445:655 ratio),
gap 24, drop shadow `0 14 28 rgba(80,30,10,.25)`, corner radius 26.

**Action button**: compact two-column grid, role icon plus a stacked action title and claim/status hint.
Role icons use the small circular portraits in `assets/simpleicons/`; full-size card artwork is reserved for card displays.
Number actions use a white glyph in a dark circle. Trailing claim/status text is muted and can wrap within the button.
States: **primary** (available role action the player holds / recommended) = primary fill, white text, white circle;
**normal** = controlFill + border; **disabled** = opacity .5 and show reason on hover (engine `action_menu.reason`).
Coup spans both columns. Order: Tax, Foreign aid, Income, Steal, Assassinate, Exchange, Coup (client can reorder).
At 10+ coins only Coup is enabled.

**Turn bar**: pill radius full, padding 14x28: avatar 56 + label (15 muted) + name (Lalezar 34) + timer pill (primary fill, "وقت الدور 0:24").
Stats pill beside it: card-back icon 34x46 + "الدكّة N", coin 20 + "البنك N" (16/700).

**Glance pills**: height 44, padding 0x20, radius 22, Cairo 16/700, gap 10, wrap. First = current claim (primary fill).
Others: players left, forced-coup threshold, round number.

**Pill** (coin counter etc.): height 40-44, radius 22, controlFill + border. Coin icon = `assets/actions/plusone.webp` at 20px.

**Player tile**: radius 40, padding 18, horizontal: info column (flex) + two cards 156x229 gap 12.
Fill = theme tile gradient. Info: avatar 52 (circle in an avatar hue + `assets/backs/mascot-face.png` at 68% width),
name (Lalezar 30, white), status (Cairo 15/600, white), optional "دورو" tag (primary pill), coin pill pinned bottom
(height 34, white 88% fill, ink text 15/700).
- **Active turn**: 4px outline in `ring` colour, offset 3.
- **Hidden card**: `assets/backs/cardback.png` (minimal coral back with mascot; same in both themes).
- **Lost card** (engine `CardView` revealed + dead): show the REAL face, greyscale, brightness .85, opacity .6, no shadow,
  with a dark pill "طاحت" centred 14px above the bottom edge. This is a hard requirement from the client.
- **Eliminated player**: both cards lost as above, whole tile desaturated to 45% and opacity .85, status "خرجت من الطرح", coins 0.
- Tile avatar hues cycle through `shared.avatarHues`.

**Event strip**: height 52, radius 26, padding 0x24, coin icon + one Cairo 16/700 line (latest public event).

## 4. Pop-ups (modal sheets)
Scrim rgba(8,12,10,.66) in dark, ~rgba(26,15,20,.45) in light. Sheet = panel style, radius 48 (challenge) / 40 (others), padding 24-32.
All sheets: title Lalezar 30, one muted context line, one choice area, buttons height 50-58 radius 29, optional countdown bar (height 10, radius 5,
primary fill on rgba(255,255,255,.14) track). Never cover the player's own hand for Response sheets (engine rule, see ANIMATIONS_AND_PROMPTS.md).
Mocked up (`reference/Table-dark-challenge.html`, `reference/Popups.html`):
| Pop-up | Engine phase | Notes |
|---|---|---|
| Challenge / block window | `Response` (stages Action/Block/Deflect) | claim card 210x309, **danger** button "تكذب!" (#B85244) + neutral "ما عنديش اعتراض", countdown "وقت القرار" |
| Target picker | action needing a target | rows 52 high with avatar 34, coins at the end, selected = primary fill |
| Lose a card | `Loss` | two real cards 140x206, selected = 4px primary outline offset 3 |
| Exchange | `Exchange` | pick N of M cards, "كمّل" |
| Game over | `GameOver` | winner avatar 110, "ربحت!", play again / lobby |
**Not designed yet** (same sheet pattern, client needs to approve): block-choice chips, Contessa deflect target, EstateClaim, ReactiveTax (customs officer),
Inspect, JesterSwap, SocialistShare, role book, home, lobby, settings, 5-6 opponent tile layout (tiles get too narrow: needs a compact vertical tile),
2-3 player layouts, hover/pressed/focus states, empty/waiting states.

## 5. Motion
Use `ANIMATIONS_AND_PROMPTS.md` section 6 (event -> cue catalogue) unchanged. Add: panel/sheet enter = 180 ms fade+rise 12px; button press = scale .97 80 ms.
Respect reduced motion. Animations never block input.

## 6. RTL and text
- Mirror layout by ordering children (start = right). Numbers/coins stay Latin digits. Mixed strings such as "Coup -7" and "+3" need bidi isolation.
- Copy: `strings.ar-tn.json` + `engine/data/content.tn.json`. 'new' strings need native review; many sentences inflect for gender (see file).

## 7. GPUI caveats to spike FIRST (not verified by me - I wrote no GPUI code)
1. Arabic shaping + bidi in GPUI text on Windows with Lalezar/Cairo (including mixed AR/Latin). If broken, this decides the toolkit.
2. webp decode (cards are webp; convert to PNG if needed).
3. Gradients: confirm linear gradient support; radial backgrounds may need to be a pre-rendered PNG per theme. No backdrop blur.
4. SVG: GPUI SVGs are typically single-colour tinted; use the provided PNGs for multi-colour art (card back, mascot).
5. Font loading/embedding, DPI scaling, window min size (suggest 1280x720).
6. GPUI is pinned to Zed's git repo, not a stable release; pin a commit.

## 8. Home + online lobby (added in hand-off #2; for client review)
Revision 2 (client: v1 looked cheap/inconsistent): one SVG icon set (no emoji), one button/chip/field scale, spacing 8/16/24/32, **Cairo only** (client supplied it; files in `assets/fonts/`; headings = Cairo 800/900 because Lalezar was not supplied - swap back only if the client wants it), fake QR replaced by a placeholder tile. Section 1 still lists Lalezar; for Home/Lobby treat Cairo as the display font.
Mockups: `reference/Home.html`, `reference/Lobby.html` (+ `common.css`). Open in a browser; append `#light` for the light theme. 1600x900, same tokens/components as sections 1-3, default dark. Not rendered in GPUI.
Content and flow come from the old app (`games/coup.html`, `online.js` `_renderLobby`/`_renderCoupLobbySettings`); layout is desktop-first.

**Home** (replaces the old setup + online-setup screens): hero panel (logo, mascot, title, tagline, primary "العب ضد الذكاء الاصطناعي", "دليل اللعب", "الإعدادات", card fan) + online panel (name field, "اعمل روم جديدة", divider, 6-char code field `ABCD12` + "انضم") + online-friends strip.
**Lobby**: right column = room code (6 boxes), QR, copy/share, invite-friends chips, leave (danger). Left = player tiles 2-col (max 6, empty-seat placeholders, host "دورو" tag, online dot, voice and kick buttons; offline tile at 60% opacity), settings panel (turn time 1-5 min counter, vs-AI toggle, Extended 14-coin toggle), big start button.
Rules kept from the old app: only the host sees settings/start; others see a waiting line; room codes use the alphabet `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`; turn time 1-5.
Decisions for the client: (1) QR camera scan dropped on desktop (kept for mobile later); (2) friends strip and voice button assume the old friends/voice features survive; (3) the old "+18"/other-games switcher is dropped because this app is Coup only; (4) "Extended (14 coins)" is an old-app option: the engine does not implement it yet, check `RULES.md` before wiring it; (5) player cap is 6 (engine limit).
Not designed: settings screen, role guide/book, name-entry first-run, error/toast states, join-failed and kicked states, mobile layouts.
