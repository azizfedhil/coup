# Coup rules as implemented (`coup-core`)

Source of truth: `assets/js/games/coup/coup_online.js` (the file's own header says the
offline `coup_logic.js` is deprecated), plus the role tables in `coup_logic.js`.
Anything that differs from the JS is listed in **§8**.

## 1. Setup

- 2–6 players (original: no explicit cap; 15 cards − 2/player must leave ≥ 3 in the deck).
- Each player: **2 coins**, **2 face-down cards**.
- Bank starts at `50 − 2·players`. It is informational only: gains are never limited by it.
- Role set = **Assassin + Contessa + one Captain-family + one Duke-family + one
  Ambassador-family role**, chosen uniformly at random per game. Deck = 3 copies of
  each of the 5 roles (15 cards), shuffled.
- First player is random. Turn order is seat order, skipping eliminated players.
- Last player with a live card wins.

| Family | Members |
|---|---|
| Duke | `duke`, `bureaucrat`, `speculator` |
| Ambassador | `ambassador`, `inquisitor`, `jester`, `socialist` |
| Captain | `captain`, `lawyer`, `customsOfficer` |

Thresholds (`extendedMode` doubles them):

| | normal | extended |
|---|---|---|
| Coup cost | 7 | 14 |
| Assassinate cost | 3 | 6 |
| Forced Coup at ≥ | 10 | 20 |

## 2. Actions

"Claim" = the role you say you have (challengeable). "Block" = roles that may be
claimed to stop it. Costs are paid up front.

| Action | Needs | Claim | Effect | Blockable by |
|---|---|---|---|---|
| `income` | – | – | +1 | – |
| `foreignAid` | – | – | +2 | the Duke-family role in play (**anyone** may block) |
| `coup` | 7 coins, target | – | pay 7; target loses a card | – |
| `tax` | Duke in play | duke | +3 | – |
| `bureaucratTax` | Bureaucrat, target | bureaucrat | take 3 from bank: you +2, target +1 | – |
| `speculatorGamble` | Speculator | speculator | gain `min(coins, 5)` | – |
| `assassinate` | 3 coins, target | assassin | pay 3; target loses a card | contessa (target only) + **deflect** |
| `exchange` | Ambassador | ambassador | draw 2, keep as many as you have live cards | – |
| `inquireExchange` | Inquisitor | inquisitor | draw 1, keep as many as you have live cards | steal-blockers (anyone) |
| `inquireInspect` | Inquisitor, target | inquisitor | privately see a random live card of target; may force them to swap it with a random deck card | steal-blockers (target) |
| `jesterDisorder` | Jester, target | jester | see §5.4 | jester (target) |
| `socialistShare` | Socialist | socialist | see §5.5 | steal-blockers (anyone) |
| `steal` | Captain, target | captain | take up to 2 coins | steal-blockers (target) |
| `invoice` | Lawyer, target | lawyer | take up to 2 coins | the Ambassador-family role in play (target) |
| `taxAssignment` | Customs Officer, chosen role | customsOfficer | see §5.2 | – |

*steal-blockers* = `[captain-family role, ambassador-family role]`, or **only**
`customsOfficer` when Customs Officer is the Captain-family role.
Untargeted claimed actions can be blocked by **any** player (original behaviour).

If you hold ≥ the forced-Coup threshold, **only Coup** is legal.

## 3. Response windows (challenge / block / deflect)

When a claimed or blockable action is declared a **Response** phase opens
(default 30 s). Everyone alive except the claimant may:

- **Challenge** (if there is a claim),
- **Block** (if blockable and allowed to, see table),
- **Pass.**

The window closes when **every** responder has passed, or on timeout (= everyone passed).

**Challenge.** The claimant reveals:
- *Has the card* → card is shuffled into the deck and replaced; **challenger loses a
  card**; then the action proceeds — or, if blockable, the block window reopens with
  challenges closed.
- *Bluffing* → **claimant loses a card; the whole action fails.**
  Refunds / penalties on a caught bluff:
  - `assassinate`: the 3 coins are refunded.
  - `speculatorGamble`: **all** the claimant's coins go to the challenger.
  - `taxAssignment`: claimant pays the challenger 1 coin.
  - Contessa deflection: the 2 coins are refunded.

**Block.** Opens a *Block* stage: the blocker's claim is challengeable by anyone but the
blocker. Everyone passes ⇒ block stands, action dies. Challenged:
- blocker *has* it ⇒ challenger loses a card, block stands;
- blocker *bluffing* ⇒ blocker loses a card, **action proceeds**.

**Deflect (Contessa).** Only the assassination target, only with ≥ 2 coins, only once
(a deflected hit can't be deflected again). Pay 2 to the bank and redirect to another
alive player who is neither you nor the assassin. This is a Contessa *claim*:
- challenged and true ⇒ challenger loses a card; the new target is hit;
- challenged and false ⇒ deflector gets the 2 coins back, loses a card, **then takes the
  assassination themselves**;
- unchallenged ⇒ the new target gets a fresh window where they may block with Contessa
  (the Assassin claim is no longer challengeable at that point — original behaviour).

## 4. Losing influence

A player with one live card loses it automatically; with two they choose.
Eliminated players are out; their turn is skipped.

## 5. Special mechanics

### 5.1 Lawyer — estate claim
Only when `lawyer` is in play. A player eliminated **while holding coins** has those
coins locked and an *estate window* opens. Any other alive player may claim it
(a Lawyer claim — challengeable). First to claim gets the window.
- Unchallenged / proven ⇒ claimant takes the coins **and loses a card**.
- Caught bluffing ⇒ claimant loses a card; coins return to the bank.
- Everyone passes / timeout ⇒ coins return to the bank.

### 5.2 Customs Officer
**Tax assignment.** Choose one of the 5 roles in play. Until the start of the officer's
next turn (or their elimination), anyone who *claims that role for a turn action* pays
the officer 1 coin first (before challenges; never refunded). One assignment per officer;
a new one replaces the old. If you can't afford the tax (plus the 3-coin assassination
cost, if any), the action is illegal.

**Reactive tax.** When `customsOfficer` is in play, after each of these, a window opens
(30 s) for any alive player except the payer to claim Customs Officer:

| Trigger | Amount |
|---|---|
| Assassination lands | 2 |
| Coup lands | 3 |
| Contessa blocks an assassination | 1 |

First claim wins; the claim is challengeable and can be blocked by claiming
`customsOfficer` (anyone). Bluff caught ⇒ claimant loses a card, no tax. Block stands ⇒
tax cancelled. Otherwise payer pays `min(amount, coins)`. The victim's card loss (for
assassination/coup) happens **after** this resolves.

### 5.3 Inquisitor
`inquireInspect`: the Inquisitor privately sees one random live card of the target and
decides: force a swap (card goes into the deck, a random card is dealt) or do nothing.

### 5.4 Jester
Draw the top deck card **and** take a random live card of the target. The Jester keeps
**one** of the two and swaps it in for one of their own live cards.
- Kept the deck card ⇒ target keeps their card; Jester's replaced card goes to the deck.
- Kept the target's card ⇒ target receives the Jester's replaced card; the deck card
  returns to the deck.
If the deck is empty, the action does nothing.

### 5.5 Socialist
Every alive opponent **must** give either 1 coin (if they have any) or 1 live card.
All coins go to the Socialist. All given cards + the Socialist's live cards form a pool
(origins hidden); the Socialist keeps as many as they have live cards (≤ 2). The rest are
dealt back randomly into the slots taken from opponents. If nobody gave a card, no
choice is needed.

## 6. Timers (defaults, `Config`)

| Window | Default | On timeout |
|---|---|---|
| Turn (`action_seconds`) | 60 s (original 1–5 min) | automatic Income +1 |
| Response (`response_seconds`) | 30 s | everyone passes ⇒ action resolves / block stands / deflect accepted |
| Single decisions (`decision_seconds`) | 60 s **(new)** | lose random card / keep current hand / no swap / Jester fizzles / Socialist gives coin else random card & keeps own cards |

## 7. Information model

The server holds `GameState` (deck + all hands). Clients get `GameView`:
own cards visible, others' face-down cards `role: None`, lost cards public. Private
data (`Inspect.revealed`, Jester temps, Exchange pool, Socialist options/pool) is only
included for the player entitled to it. Events are public.

## 8. Deviations from the JS original (all intentional)

**Bugs fixed**
1. *Estate claim advanced the turn twice* (the elimination already ran `nextTurn`, then
   skip/claim ran it again → a player lost their turn). Continuations are now deferred
   until the estate resolves.
2. *Reactive tax after a block challenge* used `nextTurn` as the continuation, so the
   assassination/coup victim **never lost their card**; and the "block was a bluff" path
   called `applyAction('reactiveTax')` after `state.pending` was cleared → `TypeError`.
   Now: tax proceeds/cancels correctly and then the victim loses the card.
3. *Failed Customs claim in a reactive tax / estate* dropped the continuation
   (`p.next` of type `applyLoss` was unhandled → treated as `nextTurn`). Fixed.
4. Contessa block of an assassination offered the reactive tax only if the block was
   *unchallenged*; a successfully-defended block skipped it. Both paths now behave alike.
5. Assassinate after a Customs pre-tax could drive coins **negative**
   (`3 coins − 1 tax − 3 cost`). The total is now checked up front.
6. Dead target mid-action (e.g. target eliminated while challenging) – action now
   fizzles instead of stealing from a corpse.
7. Jester marked the target's card `lost` mid-resolution, so a 1-card target looked
   eliminated (and could trigger estate). The card now stays in place until resolved.
8. Estate: anyone could "claim" on behalf of another player, and one player's "skip"
   closed it for everybody. Claimant is now the sender; the window closes when all pass.
9. Estate coins vanished on a failed claim; they now return to the bank.
10. Shuffles used `sort(() => 0.5 − random())` (biased); now Fisher–Yates.
11. Deflect stage allowed a "block" button for the deflector; blocking is only possible
    in the Action stage.
12. Hidden information (deck, all hands, Inspect/Jester secrets, Socialist origins) was
    broadcast to every client in shared room state.

**Additions**
- Timeouts for every decision window (original only had turn + challenge timers, so one
  AFK player froze the game).
- Phase ids + `expected_phase` to reject stale clicks; atomic `apply`.
- Structured `Event`s instead of pre-localized log strings; flavour text lives in the
  client (see `data/`).
- 2–6 player cap.

## 9. Things worth confirming with the game designer

These are preserved as-is but look accidental:
- Untargeted claimed actions (`inquireExchange`, `socialistShare`) can be blocked by
  **any** player with a "steal-blocker" role.
- After a deflection is accepted, nobody can challenge the original Assassin claim.
- The turn-timer auto-action is Income even if the player is forced to Coup.
- The Customs Officer description text says it can block another officer's tax;
  the code has no block for `taxAssignment`.
- Action help text hard-codes the non-extended costs.
- Offline `coup_logic.js` differs from online (e.g. Steal blockers, bank handling); it was
  treated as deprecated, per its own header.
