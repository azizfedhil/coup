//! Modal sheets of the Table: one generic frame (header, body, countdown, button rows) that every
//! prompt reuses, so the provisional sheets stay small and consistent. All content comes from the
//! presenter's `PromptVm`; taps are reported as `UiAction`s and never interpreted here.

use crate::{rtl::tx, theme::Theme, ui::*, Root};
use coup_presenter::{
    strings as s, ButtonKind, CountdownVm, ProgressChipVm, PromptButtonVm, PromptItemKind,
    PromptItemVm, PromptKind, PromptVm, UiAction,
};
use gpui::{prelude::*, *};

const SHEET_W: f32 = 620.;
const PAD: f32 = 28.;
const INNER_W: f32 = SHEET_W - 2. * PAD;
const MODAL_FILL: u32 = 0x1E2A24;
const SCRIM: u32 = 0x080C10A8;

/// Scrim plus sheet. The scrim covers only the players area (right column below the turn bar),
/// so a sheet can never cover the player's own cards or the action grid.
pub fn overlay(t: &Theme, prompt: &PromptVm, cx: &mut Context<Root>) -> Div {
    div().absolute().left_0().top(t.s(102.)).w(t.s(1008.)).h(t.s(734.)).rounded(t.s(44.))
        .bg(rgba(SCRIM)).flex().items_center().justify_center()
        .child(sheet(t, prompt, cx))
}

fn sheet(t: &Theme, prompt: &PromptVm, cx: &mut Context<Root>) -> Div {
    let radius = if prompt.kind == PromptKind::Response { 48. } else { 40. };
    let mut frame = div().w(t.s(SHEET_W)).max_h(t.s(716.)).flex().flex_col().gap(t.s(16.)).p(t.s(PAD))
        .rounded(t.s(radius)).bg(rgb(MODAL_FILL)).border_1().border_color(t.line).text_color(t.ink)
        .shadow(t.shadow()).overflow_hidden();
    frame = if prompt.kind == PromptKind::GameOver { frame.child(game_over_header(t, prompt)) } else { frame.child(header(t, prompt)) };
    frame = frame.child(body(t, prompt, cx));
    if let Some(countdown) = &prompt.countdown {
        frame = frame.child(countdown_block(t, countdown));
    }
    for line in button_rows(t, prompt, cx) {
        frame = frame.child(line);
    }
    frame
}

fn header(t: &Theme, prompt: &PromptVm) -> Div {
    let text_w = if prompt.hue.is_some() { INNER_W - 56. - 14. } else { INNER_W };
    let mut text = div().flex_1().min_w_0().flex().flex_col().items_end().gap(t.s(2.))
        .child(lines(t, &prompt.title, 30., FontWeight::EXTRA_BOLD, t.ink, text_w));
    if let Some(context) = &prompt.context {
        text = text.child(lines(t, context, 15., FontWeight::SEMIBOLD, t.mute, text_w));
    }
    row(t, 14.).when_some(prompt.hue, |d, hue| d.child(avatar(t, hue_color(hue), 56.))).child(text)
}

fn game_over_header(t: &Theme, prompt: &PromptVm) -> Div {
    div().flex().flex_col().items_center().gap(t.s(10.))
        .when_some(prompt.hue, |d, hue| d.child(avatar(t, hue_color(hue), 110.)))
        .child(one_line(t, &prompt.title, 30., FontWeight::EXTRA_BOLD, t.ink))
        .when_some(prompt.context.as_deref(), |d, context| d.child(one_line(t, context, 15., FontWeight::SEMIBOLD, t.mute)))
}

fn body(t: &Theme, prompt: &PromptVm, cx: &mut Context<Root>) -> Div {
    match prompt.kind {
        PromptKind::Response => response_body(t, prompt),
        PromptKind::Target => rows_body(t, prompt, cx),
        PromptKind::TaxRole => rows_body(t, prompt, cx),
        PromptKind::Loss | PromptKind::Exchange | PromptKind::JesterSwap | PromptKind::Socialist => card_grid(t, prompt, cx),
        PromptKind::Inspect => div().flex().justify_center().when_some(prompt.role.as_deref(), |d, role| {
            d.child(div().rounded(t.s(23.)).shadow(card_shadow(t)).child(card_art(t, role, 180., 264.)))
        }),
        PromptKind::EstateClaim | PromptKind::ReactiveTax => div().flex().justify_center().child(coin(t, 64.)),
        PromptKind::GameOver => div(),
    }
}

fn response_body(t: &Theme, prompt: &PromptVm) -> Div {
    let has_chips = prompt.buttons.iter().any(|button| button.row > 0);
    let (w, h) = if has_chips || prompt.progress.len() > 3 { (150., 221.) } else { (190., 280.) };
    let mut column = div().flex().flex_col().items_center().gap(t.s(14.));
    if let Some(role) = prompt.role.as_deref() {
        column = column.child(div().rounded(t.s(w * 0.13)).shadow(card_shadow(t)).child(card_art(t, role, w, h)));
    } else if let Some(glyph) = prompt.glyph.as_deref() {
        column = column.child(
            div().size(t.s(150.)).rounded_full().bg(rgb(0x1A0F14)).border_4().border_color(t.ring)
                .flex().items_center().justify_center().text_size(t.s(60.)).font_weight(FontWeight::BLACK)
                .text_color(rgb(0xFFFFFF)).child(tx(glyph)),
        );
    }
    if !prompt.progress.is_empty() {
        column = column.child(
            div().flex().flex_row_reverse().flex_wrap().justify_center().gap(t.s(8.))
                .children(prompt.progress.iter().map(|chip| progress_chip(t, chip))),
        );
    }
    column
}

fn progress_chip(t: &Theme, chip: &ProgressChipVm) -> Div {
    let (bg, fg, border) = if chip.done { (t.primary, t.on_primary, rgba(0)) } else { (t.ctrl, t.mute, t.line) };
    row(t, 8.).h(t.s(34.)).pl(t.s(14.)).pr(t.s(4.)).rounded(t.s(17.)).bg(bg).border_1().border_color(border)
        .text_color(fg).text_size(t.s(14.)).font_weight(FontWeight::BOLD).whitespace_nowrap()
        .child(avatar(t, hue_color(chip.hue), 26.))
        .child(tx(&chip.name))
}

fn rows_body(t: &Theme, prompt: &PromptVm, cx: &mut Context<Root>) -> Div {
    let mut column = div().flex().flex_col().gap(t.s(8.));
    for (index, item) in prompt.items.iter().enumerate() {
        column = column.child(choice_row(t, index, item, cx));
    }
    column
}

/// 52 px pill: target player or role. Selected = primary fill.
fn choice_row(t: &Theme, index: usize, item: &PromptItemVm, cx: &mut Context<Root>) -> Stateful<Div> {
    let (bg, fg, border) = if item.selected { (t.primary, t.on_primary, rgba(0)) } else { (t.ctrl, t.ink, t.line) };
    let lead = if item.kind == PromptItemKind::Role {
        match item.role.as_deref() {
            Some(role) => role_icon_circle(t, role, 38.),
            None => div().size(t.s(38.)),
        }
    } else {
        avatar(t, hue_color(item.hue.unwrap_or(0)), 36.)
    };
    let mut choice = row(t, 12.).id(("choice-row", index)).h(t.s(52.)).px(t.s(12.)).rounded(t.s(26.)).bg(bg)
        .border_1().border_color(border).text_color(fg)
        .child(lead)
        .child(start_text(t, &item.label, 17., FontWeight::BOLD, fg))
        .when_some(item.coins, |d, coins| d.child(coin_pill(t, &format!("{coins}"), 34., false)));
    if let Some(action) = item.action.clone() {
        choice = choice.cursor_pointer().on_click(cx.listener(move |root: &mut Root, _: &ClickEvent, _window, cx| {
            root.on_ui(action.clone(), cx);
        }));
    }
    choice
}

fn card_grid(t: &Theme, prompt: &PromptVm, cx: &mut Context<Root>) -> Div {
    let (w, h) = match prompt.items.len() {
        0..=3 => (150., 221.),
        4 => (124., 182.),
        _ => (100., 147.),
    };
    let mut grid = div().flex().flex_row_reverse().flex_wrap().justify_center().gap(t.s(14.));
    for (index, item) in prompt.items.iter().enumerate() {
        grid = grid.child(card_choice(t, index, item, w, h, cx));
    }
    grid
}

/// A card with real art; the selected one gets a 4 px ring.
fn card_choice(t: &Theme, index: usize, item: &PromptItemVm, w: f32, h: f32, cx: &mut Context<Root>) -> Stateful<Div> {
    let ring = if item.selected { t.ring } else { rgba(0) };
    let art = match item.role.as_deref() {
        Some(role) => card_art(t, role, w, h),
        None => card_back(t, w, h),
    };
    let mut tile = div().id(("card-choice", index)).flex().flex_col().items_center().gap(t.s(6.)).p(t.s(4.))
        .rounded(t.s(w * 0.13 + 8.)).border_4().border_color(ring)
        .child(art)
        .when_some(item.detail.clone(), |d, detail| d.child(one_line(t, &detail, 13., FontWeight::SEMIBOLD, t.mute)));
    if !item.disabled {
        if let Some(action) = item.action.clone() {
            tile = tile.cursor_pointer().on_click(cx.listener(move |root: &mut Root, _: &ClickEvent, _window, cx| {
                root.on_ui(action.clone(), cx);
            }));
        }
    }
    tile
}

fn countdown_block(t: &Theme, countdown: &CountdownVm) -> Div {
    div().flex().flex_col().gap(t.s(6.))
        .child(row(t, 8.)
            .child(one_line(t, &countdown.label, 15., FontWeight::SEMIBOLD, t.mute))
            .child(div().flex_1())
            .child(one_line(t, &countdown.text, 15., FontWeight::BOLD, t.ink)))
        .child(countdown_bar(t, countdown.fraction))
}

/// Buttons sharing a `row` number sit side by side; chip rows wrap and centre.
fn button_rows(t: &Theme, prompt: &PromptVm, cx: &mut Context<Root>) -> Vec<Div> {
    let last_row = prompt.buttons.iter().map(|button| button.row).max().unwrap_or(0);
    let mut out = Vec::new();
    for line_no in 0..=last_row {
        let members: Vec<(usize, &PromptButtonVm)> =
            prompt.buttons.iter().enumerate().filter(|(_, button)| button.row == line_no).collect();
        if members.is_empty() {
            continue;
        }
        let chips = members.iter().all(|(_, button)| button.kind == ButtonKind::Chip);
        let mut line = if chips {
            div().flex().flex_row_reverse().flex_wrap().justify_center().gap(t.s(10.))
        } else {
            div().flex().flex_row_reverse().gap(t.s(12.))
        };
        for (index, button) in members {
            line = if chips {
                line.child(sheet_button(t, index, button, cx))
            } else {
                line.child(div().flex_1().child(sheet_button(t, index, button, cx)))
            };
        }
        out.push(line);
    }
    out
}

fn sheet_button(t: &Theme, index: usize, button: &PromptButtonVm, cx: &mut Context<Root>) -> Stateful<Div> {
    let mut element = match button.kind {
        ButtonKind::Primary => pill_button(t, ("sheet-button", index), Kind::Primary, &button.label),
        ButtonKind::Normal => pill_button(t, ("sheet-button", index), Kind::Normal, &button.label),
        ButtonKind::Danger => pill_button(t, ("sheet-button", index), Kind::Danger, &button.label),
        ButtonKind::Chip => div().id(("sheet-button", index)).flex().items_center().h(t.s(44.)).px(t.s(20.))
            .rounded(t.s(22.)).bg(t.ctrl).border_1().border_color(t.line).text_color(t.ink)
            .text_size(t.s(16.)).font_weight(FontWeight::BOLD).whitespace_nowrap().cursor_pointer()
            .active(|style| style.opacity(0.85)).child(tx(&button.label)),
    };
    if button.enabled {
        element = element.on_click(cx.listener(move |root: &mut Root, _: &ClickEvent, _window, cx| {
            root.on_ui(UiAction::Button(index), cx);
        }));
    } else {
        element = element.opacity(0.45);
    }
    element
}

/// Small confirmation shown when leaving mid-game; covers the whole window.
pub fn leave_overlay(t: &Theme, cx: &mut Context<Root>) -> Div {
    let yes = cx.listener(|root: &mut Root, _: &ClickEvent, _window, cx| root.confirm_leave(cx));
    let no = cx.listener(|root: &mut Root, _: &ClickEvent, _window, cx| root.cancel_leave(cx));
    let frame = div().w(t.s(460.)).flex().flex_col().items_center().gap(t.s(16.)).p(t.s(PAD)).rounded(t.s(40.))
        .bg(rgb(MODAL_FILL)).border_1().border_color(t.line).text_color(t.ink).shadow(t.shadow())
        .child(one_line(t, s::LEAVE_QUESTION, 30., FontWeight::EXTRA_BOLD, t.ink))
        .child(div().w_full().child(pill_button(t, "leave-yes", Kind::Danger, s::YES).on_click(yes)))
        .child(div().w_full().child(pill_button(t, "leave-no", Kind::Normal, s::NO).on_click(no)));
    div().absolute().top_0().left_0().size_full().bg(rgba(SCRIM)).flex().items_center().justify_center().child(frame)
}
