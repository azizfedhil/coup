//! Shared components. One button scale, one chip, one field, one panel (matches design/reference/common.css).
use crate::{rtl::tx, theme::Theme};
use gpui::{prelude::*, *};

pub const HUES: [u32; 5] = [0x7FB8E8, 0xF5B93A, 0xE8896A, 0x7ED3A6, 0xF4A27C];

pub fn icon(t: &Theme, name: &str, size: f32, color: Rgba) -> Svg {
    svg().path(SharedString::from(format!("icons/{name}.svg"))).size(t.s(size)).flex_none().text_color(color)
}

/// Glass panel. RTL: children flow top-down; use `.flex_row_reverse()` for rows.
pub fn panel(t: &Theme) -> Div {
    div().flex().flex_col().gap(t.s(16.)).p(t.s(32.)).rounded(t.s(44.)).bg(t.panel).border_1().border_color(t.line).shadow(t.shadow())
}

pub fn row(t: &Theme, gap: f32) -> Div { div().flex().flex_row_reverse().items_center().gap(t.s(gap)) }

pub fn icon_circle(t: &Theme, name: &str, d: f32, bg: Rgba, fg: Rgba) -> Div {
    div().size(t.s(d)).flex_none().rounded_full().bg(bg).flex().items_center().justify_center().child(icon(t, name, d * 0.5, fg))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Primary, Normal, Danger }

pub fn button(t: &Theme, id: impl Into<ElementId>, kind: Kind, large: bool, ico: &str, label: &str) -> Stateful<Div> {
    let h = if large { 64. } else { 56. };
    let (bg, hover, fg, bd, circle) = match kind {
        Kind::Primary => (t.primary, t.primary, t.on_primary, rgba(0), rgba(0xFFFFFF33)),
        Kind::Normal => (t.ctrl, t.ctrl_hover, t.ink, t.line, t.chip),
        Kind::Danger => (rgba(0), rgba(0xB8524426), t.danger, t.danger, rgba(0xB8526829)),
    };
    let c = h - 16.;
    div().id(id).flex().flex_row_reverse().items_center().gap(t.s(12.)).h(t.s(h)).w_full().px(t.s(8.)).rounded(t.s(h / 2.))
        .bg(bg).border_1().border_color(bd).text_color(fg).font_weight(FontWeight::BOLD).text_size(t.s(if large { 20. } else { 18. }))
        .cursor_pointer().hover(move |s| s.bg(hover)).active(|s| s.opacity(0.85))
        .child(icon_circle(t, ico, c, circle, fg))
        .child(div().flex_1().text_center().child(tx(label)))
        .child(div().w(t.s(c)))
}

pub fn chip(t: &Theme, label: &str, on: bool) -> Div {
    let (bg, fg) = if on { (t.primary, t.on_primary) } else { (t.ctrl, t.ink) };
    div().flex().items_center().h(t.s(40.)).px(t.s(16.)).rounded(t.s(20.)).bg(bg).border_1().border_color(if on { rgba(0) } else { t.line })
        .text_color(fg).font_weight(FontWeight::BOLD).text_size(t.s(15.)).child(tx(label))
}

pub fn label(t: &Theme, text: &str) -> Div { div().px(t.s(12.)).text_size(t.s(15.)).font_weight(FontWeight::BOLD).text_color(t.mute).child(tx(text)) }

pub fn divider_label(t: &Theme, text: &str) -> Div {
    let rule = || div().flex_1().h(px(1.5)).bg(t.line);
    div().flex().items_center().gap(t.s(16.)).text_size(t.s(15.)).font_weight(FontWeight::SEMIBOLD).text_color(t.mute)
        .child(rule()).child(tx(text)).child(rule())
}

pub fn avatar(t: &Theme, hue: u32, d: f32) -> Div {
    div().size(t.s(d)).flex_none().rounded_full().bg(rgb(hue)).flex().items_center().justify_center()
        .child(img("backs/mascot-face.png").w(t.s(d * 0.68)))
}

/// Plain pill button without icon circle (pop-up buttons, height 50-58).
pub fn pill_button(t: &Theme, id: impl Into<ElementId>, kind: Kind, label: &str) -> Stateful<Div> {
    let (bg, fg, bd) = match kind {
        Kind::Primary => (t.primary, t.on_primary, rgba(0)),
        Kind::Normal => (t.ctrl, t.ink, t.line),
        Kind::Danger => (t.danger, rgb(0xFFFFFF), rgba(0)),
    };
    div().id(id).flex().items_center().justify_center().h(t.s(56.)).w_full().rounded(t.s(28.)).bg(bg).border_1().border_color(bd)
        .text_color(fg).font_weight(FontWeight::BOLD).text_size(t.s(18.)).cursor_pointer().active(|s| s.opacity(0.85)).child(tx(label))
}

pub fn coin(t: &Theme, d: f32) -> Img { img("ui/coin.png").size(t.s(d)).flex_none() }

pub fn coin_pill(t: &Theme, text: &str, d: f32, on_tile: bool) -> Div {
    let (bg, fg) = if on_tile { (rgba(0xFFFFFFE0), rgb(0x1A0F14)) } else { (t.ctrl, t.ink) };
    row(t, 8.).h(t.s(d)).px(t.s(d * 0.4)).rounded(t.s(d / 2.)).bg(bg).text_color(fg).font_weight(FontWeight::BOLD)
        .border_1().border_color(if on_tile { rgba(0) } else { t.line }).text_size(t.s(if on_tile { 15. } else { 16. }))
        .child(coin(t, 20.)).child(tx(text))
}

/// Compact circular role art used by action buttons. The full-size card art belongs on cards.
pub fn role_icon_circle(t: &Theme, role: &str, d: f32) -> Div {
    let extension = match role {
        "bureaucrat" | "customsOfficer" | "inquisitor" | "jester" | "lawyer" | "socialist" | "speculator" => "webp",
        _ => "png",
    };
    div().size(t.s(d)).flex_none().rounded_full().overflow_hidden().bg(rgb(0x1A0F14))
        .child(img(SharedString::from(format!("simpleicons/{role}.{extension}"))).size(t.s(d)))
}

// ── Text fitting ────────────────────────────────────────────────────────────
// `tx` turns a logical string into a *visual* one, so a line that GPUI wraps by itself would
// read in the wrong order. Every multi-line text is therefore split into logical lines first
// (`wrap_lines`) and each line is converted on its own. Widths are estimates in design px.

/// Rough width in design px of `text` drawn at `size`.
pub fn est_width(text: &str, size: f32) -> f32 {
    let em: f32 = text
        .chars()
        .map(|c| match c {
            ' ' => 0.28,
            '\u{064B}'..='\u{065F}' | '\u{0670}' => 0.0,
            c if c.is_ascii() => 0.6,
            _ => 0.56,
        })
        .sum();
    em * size
}

/// Largest size in `min..=max` at which `text` fits in `max_w` on one line.
pub fn fit_size(text: &str, max_w: f32, max: f32, min: f32) -> f32 {
    let width = est_width(text, 1.0);
    if width <= 0.0 {
        return max;
    }
    (max_w / width).clamp(min, max)
}

/// Greedy word wrap into logical lines no wider than `max_w`.
pub fn wrap_lines(text: &str, size: f32, max_w: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() { word.to_owned() } else { format!("{current} {word}") };
        if current.is_empty() || est_width(&candidate, size) <= max_w {
            current = candidate;
        } else {
            lines.push(std::mem::take(&mut current));
            current = word.to_owned();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Right-aligned (RTL start) block of wrapped text.
pub fn lines(t: &Theme, text: &str, size: f32, weight: FontWeight, color: Rgba, max_w: f32) -> Div {
    let mut block = div().flex().flex_col().items_end().text_size(t.s(size)).font_weight(weight).text_color(color);
    for line in wrap_lines(text, size, max_w) {
        block = block.child(div().whitespace_nowrap().child(tx(&line)));
    }
    block
}

/// Single line that never wraps.
pub fn one_line(t: &Theme, text: &str, size: f32, weight: FontWeight, color: Rgba) -> Div {
    div().whitespace_nowrap().text_size(t.s(size)).font_weight(weight).text_color(color).child(tx(text))
}

// ── Table pieces shared by the screen and the sheets ────────────────────────

/// Countdown track with a primary fill that drains towards the start (right in RTL).
pub fn countdown_bar(t: &Theme, fraction: f32) -> Div {
    div().h(t.s(10.)).w_full().rounded(t.s(5.)).bg(rgba(0xFFFFFF24)).flex().flex_row_reverse()
        .child(div().h_full().w(relative(fraction.clamp(0., 1.))).rounded(t.s(5.)).bg(t.primary))
}

/// Real card art, `w` x `h` design px.
pub fn card_art(t: &Theme, role: &str, w: f32, h: f32) -> Img {
    img(SharedString::from(format!("cards_png/{role}.png"))).w(t.s(w)).h(t.s(h)).rounded(t.s(w * 0.13)).flex_none()
}

/// Card back, `w` x `h` design px.
pub fn card_back(t: &Theme, w: f32, h: f32) -> Img {
    img("backs/cardback.png").w(t.s(w)).h(t.s(h)).rounded(t.s(w * 0.13)).flex_none()
}

/// Soft drop shadow under a card.
pub fn card_shadow(t: &Theme) -> Vec<BoxShadow> {
    vec![BoxShadow { color: hsla(0., 0., 0., 0.35), offset: point(px(0.), t.s(10.)), blur_radius: t.s(22.), spread_radius: px(0.), inset: false }]
}

/// Dark pill laid over a lost card.
pub fn lost_tag(t: &Theme, label: &str, small: bool) -> Div {
    let (h, size, bottom) = if small { (28., 13., 10.) } else { (34., 15., 14.) };
    div().absolute().bottom(t.s(bottom)).left_0().right_0().flex().justify_center()
        .child(div().h(t.s(h)).px(t.s(14.)).rounded(t.s(h / 2.)).bg(rgba(0x1A0F14D1)).text_color(rgb(0xFFFFFF))
            .text_size(t.s(size)).font_weight(FontWeight::BOLD).flex().items_center().whitespace_nowrap().child(tx(label)))
}

/// Avatar colour for a presenter hue index.
pub fn hue_color(index: usize) -> u32 {
    HUES[index % HUES.len()]
}

/// Text that starts at the RTL start edge (right) of a flexible cell and never wraps.
pub fn start_text(t: &Theme, text: &str, size: f32, weight: FontWeight, color: Rgba) -> Div {
    div().flex_1().min_w_0().overflow_hidden().flex().flex_row_reverse().whitespace_nowrap()
        .text_size(t.s(size)).font_weight(weight).text_color(color).child(div().child(tx(text)))
}

/// Places one child at the RTL start edge (right) of a full-width row.
pub fn at_start(child: impl IntoElement) -> Div {
    div().w_full().flex().flex_row_reverse().child(child)
}
