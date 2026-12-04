//! The Table screen. It draws a `TableVm` and reports taps as `UiAction`s; it never reads engine
//! state and never decides a rule. Everything is laid out in 1600x900 design px (see `Theme::s`):
//!
//! ```text
//!  right column 500: hand panel 422 + gap 24 + actions panel 390                     = 836
//!  left column 1008: turn bar 84 + 18 + pills 44 + 18 + players panel 672           = 836
//! ```

use crate::{rtl::tx, sheets, strings as app_s, theme::Theme, ui::*, Root};
use coup_presenter::{
    strings as s, ActionGlyphVm, ActionState, ActionVm, CardVm, HandCardVm, SeatVm, TableVm,
    UiAction,
};
use gpui::{prelude::*, *};

const WHITE: u32 = 0xFFFFFF;
const DARK_CIRCLE: u32 = 0x1A0F14;

pub fn view(root: &mut Root, t: &Theme, cx: &mut Context<Root>) -> Div {
    let Some(vm) = root.table_vm() else {
        return no_game(t, cx);
    };

    let left = div().w(t.s(500.)).h_full().flex_none().flex().flex_col().gap(t.s(24.))
        .child(hand_panel(t, &vm))
        .child(actions_panel(t, &vm, cx));

    let right = div().flex_1().h_full().flex().flex_col().gap(t.s(18.))
        .child(top_bar(t, &vm, cx))
        .child(pills_row(t, &vm))
        .child(players_panel(t, &vm));

    let mut base = div().size_full().relative().flex().flex_row_reverse().gap(t.s(28.)).child(left).child(right);
    if let Some(prompt) = &vm.prompt {
        base = base.child(sheets::overlay(t, prompt, cx));
    }
    if root.leave_confirm {
        base = base.child(sheets::leave_overlay(t, cx));
    }
    base
}

fn no_game(t: &Theme, cx: &mut Context<Root>) -> Div {
    let home = cx.listener(|root: &mut Root, _: &ClickEvent, _window, cx| root.go_home(cx));
    div().size_full().flex().flex_col().items_center().justify_center().gap(t.s(20.))
        .child(one_line(t, app_s::NO_GAME, 30., FontWeight::EXTRA_BOLD, t.ink))
        .child(div().w(t.s(320.)).child(pill_button(t, "no-game-home", Kind::Primary, s::HOME).on_click(home)))
}

// ── right column of the window: hand and actions ────────────────────────────

fn hand_panel(t: &Theme, vm: &TableVm) -> Div {
    let header = row(t, 12.)
        .child(div().flex_1().flex().flex_col().items_end()
            .child(one_line(t, s::YOUR_CARDS, 34., FontWeight::EXTRA_BOLD, t.ink))
            .child(one_line(t, s::HIDE_HINT, 15., FontWeight::SEMIBOLD, t.mute)))
        .child(coin_pill(t, &s::fill(s::COINS_COUNT, &[("n", vm.my_coins.to_string())]), 44., false));
    panel(t).h(t.s(422.)).flex_none().gap(t.s(18.)).py(t.s(26.)).px(t.s(28.)).overflow_hidden()
        .child(header)
        .child(row(t, 24.).justify_center().children(vm.hand.iter().map(|card| hand_card(t, card))))
}

fn hand_card(t: &Theme, card: &HandCardVm) -> Div {
    let frame = div().relative().flex_none().rounded(t.s(26.));
    match card.role.as_deref() {
        Some(role) if card.lost => frame
            .child(card_art(t, role, 200., 294.).grayscale(true).opacity(0.6))
            .child(lost_tag(t, s::LOST_CARD_TAG, false)),
        Some(role) => frame.shadow(card_shadow(t)).child(card_art(t, role, 200., 294.)),
        None => frame.shadow(card_shadow(t)).child(card_back(t, 200., 294.)),
    }
}

fn actions_panel(t: &Theme, vm: &TableVm, cx: &mut Context<Root>) -> Div {
    // Row height shrinks (58 -> 52) when expansion roles add a fifth row, so the grid always fits.
    const GAP: f32 = 10.;
    const AVAILABLE: f32 = 302.;
    let wide = vm.actions.iter().filter(|action| action.wide).count();
    let narrow = vm.actions.len() - wide;
    let rows = (narrow + 1) / 2 + wide;
    let row_h = if rows == 0 {
        58.
    } else {
        ((AVAILABLE - GAP * (rows as f32 - 1.)) / rows as f32).floor().clamp(40., 58.)
    };
    let mut grid = div().flex().flex_row_reverse().flex_wrap().gap(t.s(GAP));
    for (index, action) in vm.actions.iter().enumerate() {
        let width = if action.wide { 442. } else { 215. };
        grid = grid.child(action_button(t, index, action, width, row_h, cx));
    }
    panel(t).h(t.s(390.)).flex_none().gap(t.s(12.)).py(t.s(22.)).px(t.s(28.)).overflow_hidden()
        .child(at_start(one_line(t, s::PICK_ACTION, 30., FontWeight::EXTRA_BOLD, t.ink)))
        .child(grid)
}

fn action_button(t: &Theme, index: usize, action: &ActionVm, width: f32, height: f32, cx: &mut Context<Root>) -> Stateful<Div> {
    let primary = action.state == ActionState::Primary;
    let (bg, fg, border, tag_color) = if primary {
        (t.primary, t.on_primary, rgba(0), t.on_primary)
    } else {
        (t.ctrl, t.ink, t.line, t.mute)
    };
    let circle = (height - 14.).min(42.);
    let glyph = match &action.glyph {
        ActionGlyphVm::Role(role) => role_icon_circle(t, role, circle),
        ActionGlyphVm::Text(text) => div().size(t.s(circle)).flex_none().rounded_full()
            .bg(if primary { rgb(WHITE) } else { rgb(DARK_CIRCLE) })
            .text_color(if primary { t.primary } else { rgb(WHITE) })
            .flex().items_center().justify_center().font_weight(FontWeight::EXTRA_BOLD)
            .text_size(t.s(circle * 0.4)).whitespace_nowrap().child(tx(text)),
    };
    let text_w = width - circle - 8. - 8. - 12. - 2.;
    let details = div().flex_1().min_w_0().overflow_hidden().flex().flex_col().items_end().justify_center().gap(t.s(1.))
        .child(one_line(t, &action.label, fit_size(&action.label, text_w, 16., 11.), FontWeight::BOLD, fg))
        .when(!action.tag.is_empty(), |d| {
            d.child(one_line(t, &action.tag, fit_size(&action.tag, text_w, 12., 9.5), FontWeight::SEMIBOLD, tag_color))
        });
    let mut button = div().id(("action", index)).flex().flex_row_reverse().items_center().gap(t.s(8.))
        .w(t.s(width)).h(t.s(height)).flex_none().pr(t.s(8.)).pl(t.s(12.)).rounded(t.s(height / 2.))
        .bg(bg).border_1().border_color(border).text_color(fg)
        .child(glyph).child(details);
    if action.state == ActionState::Disabled {
        button = button.opacity(0.5);
    } else {
        let chosen = action.action;
        button = button.cursor_pointer().active(|style| style.opacity(0.85)).on_click(cx.listener(
            move |root: &mut Root, _: &ClickEvent, _window, cx| root.on_ui(UiAction::ChooseAction(chosen), cx),
        ));
    }
    button
}

// ── left column of the window: header, pills, players ───────────────────────

fn top_bar(t: &Theme, vm: &TableVm, cx: &mut Context<Root>) -> Div {
    let leave = cx.listener(|root: &mut Root, _: &ClickEvent, _window, cx| root.request_leave(cx));
    let name_size = fit_size(&vm.turn.name, 300., 34., 22.);
    let turn = row(t, 16.).flex_1().h_full().px(t.s(28.)).rounded_full().bg(t.panel).border_1().border_color(t.line)
        .shadow(t.shadow())
        .child(avatar(t, hue_color(vm.turn.hue), 56.))
        .child(div().flex_1().min_w_0().flex().flex_col().items_end()
            .child(one_line(t, &vm.turn.turn_label, 15., FontWeight::SEMIBOLD, t.mute))
            .child(one_line(t, &vm.turn.name, name_size, FontWeight::EXTRA_BOLD, t.ink)))
        .when(!vm.turn.timer_text.is_empty(), |d| {
            d.child(chip(t, &format!("{} {}", vm.turn.timer_label, vm.turn.timer_text), true)
                .h(t.s(44.)).px(t.s(20.)).text_size(t.s(16.)).whitespace_nowrap())
        })
        .child(div().id("leave-game").cursor_pointer().on_click(leave).child(icon_circle(t, "door", 44., t.ctrl, t.ink)));
    let stats = row(t, 22.).h_full().px(t.s(28.)).rounded_full().bg(t.panel).border_1().border_color(t.line)
        .shadow(t.shadow()).font_weight(FontWeight::BOLD).whitespace_nowrap()
        .child(row(t, 8.).child(card_back(t, 34., 46.)).child(tx(&format!("{} {}", s::DECK, vm.deck))))
        .child(row(t, 8.).child(coin(t, 20.)).child(tx(&format!("{} {}", s::BANK, vm.bank))));
    row(t, 18.).h(t.s(84.)).flex_none().child(turn).child(stats)
}

fn pills_row(t: &Theme, vm: &TableVm) -> Div {
    div().h(t.s(44.)).flex_none().overflow_hidden().flex().flex_row_reverse().items_center().gap(t.s(10.))
        .children(vm.pills.iter().map(|pill| {
            chip(t, &pill.label, pill.primary).h(t.s(44.)).px(t.s(20.)).text_size(t.s(16.)).whitespace_nowrap().flex_none()
        }))
}

fn players_panel(t: &Theme, vm: &TableVm) -> Div {
    // Tile geometry: two columns; two rows get full-size 156x229 cards, more rows shrink to fit.
    const GRID_H: f32 = 564.;
    const ROW_GAP: f32 = 18.;
    let tile_rows = (vm.seats.len() + 1) / 2;
    let tile_h = if tile_rows <= 2 { 273. } else { ((GRID_H - ROW_GAP * (tile_rows as f32 - 1.)) / tile_rows as f32).floor() };
    let card_h = (tile_h - 36.).min(229.);
    let card_w = (card_h * 156. / 229.).floor();
    let mut grid = div().flex().flex_row_reverse().flex_wrap().gap(t.s(ROW_GAP)).flex_none();
    for seat in &vm.seats {
        grid = grid.child(seat_tile(t, seat, 472., tile_h, card_w, card_h));
    }
    let mut strip = row(t, 12.).h(t.s(52.)).flex_none().px(t.s(24.)).rounded(t.s(26.)).bg(t.ctrl).border_1().border_color(t.line)
        .child(coin(t, 20.))
        .child(start_text(t, &vm.event, 16., FontWeight::BOLD, t.ink));
    if let Some(banner) = &vm.banner {
        let label = match &vm.banner_timer {
            Some(timer) => format!("{banner} · {timer}"),
            None => banner.clone(),
        };
        strip = strip.child(chip(t, &label, true).h(t.s(36.)).text_size(t.s(14.)).whitespace_nowrap().flex_none());
    }
    panel(t).relative().h(t.s(672.)).flex_none().p(t.s(20.)).gap(t.s(16.)).overflow_hidden()
        .child(grid)
        .child(div().flex_1())
        .child(strip)
        .children(vm.toast.iter().map(|toast| {
            div().absolute().left_0().right_0().bottom(t.s(92.)).flex().justify_center()
                .child(div().px(t.s(18.)).py(t.s(8.)).rounded(t.s(20.)).bg(t.danger).text_color(rgb(WHITE))
                    .font_weight(FontWeight::BOLD).text_size(t.s(16.)).whitespace_nowrap().child(tx(toast)))
        }))
}

fn seat_tile(t: &Theme, seat: &SeatVm, tile_w: f32, tile_h: f32, card_w: f32, card_h: f32) -> Div {
    let info_w = tile_w - 36. - 2. * card_w - 24.;
    let avatar_d = if tile_h < 220. { 40. } else { 52. };
    let name_size = fit_size(&seat.name, info_w, 30., 16.);
    let top = div().flex().flex_col().items_end().gap(t.s(6.))
        .child(avatar(t, hue_color(seat.hue), avatar_d))
        .child(one_line(t, &seat.name, name_size, FontWeight::EXTRA_BOLD, rgb(WHITE)))
        .child(lines(t, &seat.status, 14., FontWeight::SEMIBOLD, rgb(WHITE), info_w))
        .when(seat.active, |d| {
            d.child(div().h(t.s(30.)).px(t.s(14.)).rounded(t.s(15.)).bg(t.primary).flex().items_center()
                .text_size(t.s(14.)).font_weight(FontWeight::BOLD).text_color(t.on_primary).whitespace_nowrap().child(tx(s::ACTIVE_TAG)))
        });
    let info = div().flex_1().min_w_0().overflow_hidden().flex().flex_col().items_end().justify_between()
        .child(top)
        .child(coin_pill(t, &seat.coins.to_string(), 34., true));
    let cards = div().flex().flex_row_reverse().gap(t.s(12.)).flex_none()
        .children(seat.cards.iter().map(|card| seat_card(t, card, card_w, card_h)));
    div().w(t.s(tile_w)).h(t.s(tile_h)).flex_none().rounded(t.s(40.)).bg(t.tile()).border_4()
        .border_color(if seat.active { t.ring } else { rgba(0) }).p(t.s(14.))
        .flex().flex_row_reverse().gap(t.s(12.)).text_color(rgb(WHITE)).overflow_hidden()
        .when(seat.out, |d| d.opacity(0.85))
        .child(info)
        .child(cards)
}

fn seat_card(t: &Theme, card: &CardVm, w: f32, h: f32) -> Div {
    match card.role.as_deref() {
        Some(role) if card.lost => div().relative().flex_none()
            .child(card_art(t, role, w, h).grayscale(true).opacity(0.6))
            .child(lost_tag(t, s::LOST_CARD_TAG, h < 200.)),
        Some(role) => div().flex_none().child(card_art(t, role, w, h)),
        None => div().flex_none().rounded(t.s(w * 0.13)).shadow(card_shadow(t)).child(card_back(t, w, h)),
    }
}
