//! Arabic (Tunisian) UI copy and simple `{placeholder}` substitution.
//!
//! Strings copied from `design/strings.ar-tn.json` or `content.tn.json` carry no marker.
//! Every string invented for this stage is marked `// REVIEW` for a native speaker.

// ── Approved copy (design/strings.ar-tn.json) ───────────────────────────────

/// Own-hand title.
pub const YOUR_CARDS: &str = "كوارطك";
/// Own-hand privacy hint.
pub const HIDE_HINT: &str = "ما تورّيهمش لحد";
/// Action grid title.
pub const PICK_ACTION: &str = "اختار حركة";
/// Turn timer label.
pub const TURN_TIMER: &str = "وقت الدور";
/// Turn-owner label.
pub const TURN_OF: &str = "الدور متاع";
/// Decision timer label.
pub const DECISION_TIMER: &str = "وقت القرار";
/// Deck label.
pub const DECK: &str = "الدكّة";
/// Bank label.
pub const BANK: &str = "البنك";
/// Players-left pill template.
pub const PLAYERS_LEFT: &str = "{n} لاعبين في الطرح";
/// Forced-coup pill template.
pub const FORCED_COUP: &str = "Coup إجباري من {n} فلوس";
/// Active-turn tag.
pub const ACTIVE_TAG: &str = "دورو";
/// Eliminated-player status.
pub const ELIMINATED: &str = "خرجت من الطرح";
/// One-live-card status.
pub const ONE_CARD_LEFT: &str = "كارتة وحدة بقات";
/// Idle-player status.
pub const WAITING: &str = "يستنى";
/// Hint under a challengeable claim.
pub const CHALLENGE_HINT: &str = "كان طلعت صادقة، إنت تخسر كارتة. كان تكذب، هي تخسر";
/// Target sheet title.
pub const PICK_TARGET: &str = "اختيار الهدف";
/// Confirm button label.
pub const CONTINUE: &str = "كمّل";
/// Cancel button label.
pub const CANCEL: &str = "إلغاء";
/// Pass button label.
pub const NO_OBJECTION: &str = "ما عنديش اعتراض";
/// Challenge button label.
pub const CHALLENGE: &str = "تكذب!";
/// Loss sheet title.
pub const PICK_LOSS: &str = "اختار كارتة تخسرها";
/// Loss confirm button label.
pub const LOSE_THIS: &str = "خسّر هاذي";
/// New-game button label.
pub const NEW_GAME: &str = "ڨيم جديدة";
/// Game-over "last one standing" line.
pub const LAST_STANDING: &str = "آخر وحدة بقات في الطرح";
/// Lost-card tag.
pub const LOST_CARD_TAG: &str = "طاحت";
/// Timeout event line.
pub const TIMEOUT_LINE: &str = "الوقت وفى، تعدّى الدور";
/// Coin-count template.
pub const COINS_COUNT: &str = "{n} فلوس";

// ── Table: status, banner, glyphs ───────────────────────────────────────────

/// Bot-is-thinking seat status. // REVIEW
pub const THINKING: &str = "يفكّر...";
/// Waiting banner template. // REVIEW
pub const WAITING_FOR: &str = "نستناو {names}";
/// Waiting banner overflow suffix when more than two players are awaited. // REVIEW
pub const AND_MORE: &str = "+{n}";
/// Claim tag on an action button. // REVIEW
pub const CLAIM_ROLE: &str = "تقول عندي {role}";
/// Claim line: "{name}: عندي {role}". // REVIEW
pub const CLAIM_EVENT: &str = "{name}: عندي {role}";
/// Seat status for the actor of a claimed action. // REVIEW
pub const CLAIM_STATUS: &str = "{action}: عندي {role}";
/// Seat status for the blocker. // REVIEW
pub const BLOCK_STATUS: &str = "تسكير بـ{role}";
/// Seat status for the deflector. // REVIEW
pub const DEFLECT_STATUS: &str = "تحويل الاغتيال";
/// Assassinate action title with the live cost. // REVIEW
pub const ASSASSINATE_TITLE: &str = "اغتيال -{n}";
/// Coup action title with the live cost. // REVIEW
pub const COUP_TITLE: &str = "Coup -{n}";
/// Glyph of Income.
pub const PLUS_ONE: &str = "+1";
/// Glyph of Foreign Aid.
pub const PLUS_TWO: &str = "+2";
/// Disabled reason: forced coup. // REVIEW
pub const REASON_MUST_COUP: &str = "Coup إجباري";
/// Disabled reason: not enough coins. // REVIEW
pub const REASON_NOT_ENOUGH: &str = "فلوسك ما يكفيوش";
/// Disabled reason: no targets. // REVIEW
pub const REASON_NO_TARGETS: &str = "ما فما حد";
/// Disabled reason: cannot cover the Customs tax. // REVIEW
pub const REASON_TAX: &str = "فلوسك ما يغطيوش الضريبة";

// ── Event strip ─────────────────────────────────────────────────────────────

/// Action without a claim. // REVIEW
pub const ACTION_EVENT: &str = "{name}: {action}";
/// Challenge event. // REVIEW
pub const CHALLENGED_EVENT: &str = "{name}: تكذب!";
/// Challenge failed: the card was real. // REVIEW
pub const CHALLENGE_FAILED_EVENT: &str = "كارطة {role} صحيحة — {name}: خسارة كارتة";
/// Bluff caught. // REVIEW
pub const BLUFF_EVENT: &str = "كذبة مكشوفة: {name}";
/// Block declared. // REVIEW
pub const BLOCK_EVENT: &str = "تسكير بـ{role}: {name}";
/// Card lost. // REVIEW
pub const CARD_LOST_EVENT: &str = "خسارة كارتة: {name} ({role})";
/// Player eliminated. // REVIEW
pub const OUT_EVENT: &str = "خروج من الطرح: {name}";
/// Game winner. // REVIEW
pub const WIN_EVENT: &str = "الفايز: {name}";
/// Turn started. // REVIEW
pub const TURN_EVENT: &str = "الدور متاع {name}";

// ── Response sheet ──────────────────────────────────────────────────────────

/// Block chip label. // REVIEW
pub const BLOCK_WITH: &str = "تسكير بـ{role}";
/// Deflect button label. // REVIEW
pub const DEFLECT: &str = "حوّل (2)";
/// Deflect claim title. // REVIEW
pub const DEFLECT_TITLE: &str = "تحويل الاغتيال: {deflector} ← {target}";
/// Deflect claim pill (short form). // REVIEW
pub const DEFLECT_PILL: &str = "تحويل: {deflector}";
/// Hint when the claim can be blocked but not challenged. // REVIEW
pub const BLOCK_HINT: &str = "تنجم تسكّرها كان عندك الكارطة";
/// Deflect target sheet context. // REVIEW
pub const DEFLECT_CONTEXT: &str = "تحويل الاغتيال لواحد آخر";

// ── Loss ────────────────────────────────────────────────────────────────────

/// Loss reason: challenge failed. // REVIEW
pub const LOSS_CHALLENGE: &str = "التحدّي: الكارطة صحيحة";
/// Loss reason: bluff caught. // REVIEW
pub const LOSS_BLUFF: &str = "كذبة مكشوفة";
/// Loss reason: false block. // REVIEW
pub const LOSS_BLOCK: &str = "تسكير كاذب";
/// Loss reason: assassinated. // REVIEW
pub const LOSS_ASSASSINATED: &str = "اغتيال";
/// Loss reason: couped. // REVIEW
pub const LOSS_COUPED: &str = "Coup";
/// Loss reason: estate inheritance cost. // REVIEW
pub const LOSS_ESTATE: &str = "ميراث: ثمنو كارتة";

// ── Exchange, tax role, estate, reactive tax, inspect, jester, socialist ────

/// Exchange title. // REVIEW
pub const EXCHANGE_KEEP: &str = "اختار {n} كوارط تبقى معاك";
/// Exchange card from the deck. // REVIEW
pub const FROM_DECK: &str = "من الدكّة";
/// Exchange card from the hand. // REVIEW
pub const FROM_HAND: &str = "من كوارطك";
/// Tax-role sheet context. // REVIEW
pub const PICK_ROLE: &str = "اختار دور";
/// Estate prompt. // REVIEW
pub const ESTATE_QUESTION: &str = "{name} خرج: ورث {coins} فلوس؟";
/// Estate prompt context. // REVIEW
pub const ESTATE_CONTEXT: &str = "الأول يدّعي ياخو";
/// Claim button. // REVIEW
pub const CLAIM: &str = "ندّعي";
/// Reactive tax prompt. // REVIEW
pub const REACTIVE_TAX_QUESTION: &str = "ضريبة +{amount}: تدّعيها؟";
/// Reactive tax context. // REVIEW
pub const REACTIVE_TAX_CONTEXT: &str = "الأول يدّعي ياخو";
/// Reactive tax pass button. // REVIEW
pub const NO_CLAIM: &str = "ما عنديش";
/// Inspect title. // REVIEW
pub const INSPECT_TITLE: &str = "كارطة {name}";
/// Inspect context. // REVIEW
pub const INSPECT_CONTEXT: &str = "تخلّيها ولا تبدّلها بكارطة من الدكّة";
/// Inspect keep button. // REVIEW
pub const LEAVE_CARD: &str = "خلّيها";
/// Inspect swap button. // REVIEW
pub const SWAP_CARD: &str = "بدّلها";
/// Jester step one title. // REVIEW
pub const JESTER_PICK_TEMP: &str = "اختار كارتة تبقى معاك";
/// Jester step two title. // REVIEW
pub const JESTER_REPLACE: &str = "اختار كارتة تبدّلها";
/// Jester step two context. // REVIEW
pub const JESTER_REPLACE_CONTEXT: &str = "الكارتة اللي اخترتها تعوّض كارتة من كوارطك";
/// Jester back button. // REVIEW
pub const BACK: &str = "رجوع";
/// Jester target card tag. // REVIEW
pub const TARGET_CARD: &str = "كارطة الهدف";
/// Socialist opponent title. // REVIEW
pub const SOCIALIST_GIVE: &str = "حاجة تعطيها";
/// Socialist opponent context. // REVIEW
pub const SOCIALIST_GIVE_CONTEXT: &str = "فلوس ولا كارطة";
/// Socialist coin button. // REVIEW
pub const GIVE_COIN: &str = "فلوس (1)";
/// Socialist actor title. // REVIEW
pub const SOCIALIST_KEEP: &str = "اختار {n} كوارط تبقى معاك";

// ── Game over, leave, toast ─────────────────────────────────────────────────

/// Game-over winner line. // REVIEW
pub const WINNER: &str = "{name}: الفايز";
/// Home button. // REVIEW
pub const HOME: &str = "الرئيسية";
/// Leave confirmation title. // REVIEW
pub const LEAVE_QUESTION: &str = "تخرج من اللعبة؟";
/// Yes button. // REVIEW
pub const YES: &str = "إيه";
/// No button. // REVIEW
pub const NO: &str = "لا";
/// Generic rejection toast. // REVIEW
pub const ACTION_NOT_ALLOWED: &str = "ما ينفعش";

/// Replaces each `{key}` occurrence with its supplied value.
pub fn fill(template: &str, values: &[(&str, String)]) -> String {
    let mut line = template.to_owned();
    for (key, value) in values {
        line = line.replace(&format!("{{{key}}}"), value);
    }
    line
}
