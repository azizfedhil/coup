use crate::{rtl::tx, ui::*, Root, Screen, theme::Theme};
use gpui::{prelude::*, *};

pub struct LobbyState { pub turn_min: u8, pub vs_ai: bool, pub extended: bool }
impl Default for LobbyState { fn default() -> Self { Self { turn_min: 2, vs_ai: false, extended: true } } }

// Static demo data until the server exists.
const PLAYERS: [(&str, &str, bool, bool); 4] = [("سامي", "دورو", true, true), ("ياسين", "متصل", true, false), ("مريم", "متصل", true, false), ("وسيم", "غير متصل", false, false)];
const CODE: &str = "K7MQ4X";

fn toggle(t: &Theme, id: &'static str, on: bool) -> Stateful<Div> {
    let knob = t.s(24.);
    let (bg, bd, kc) = if on { (t.primary, rgba(0), rgb(0xFFFFFF)) } else { (t.chip, t.line, t.mute) };
    div().id(id).w(t.s(60.)).h(t.s(34.)).flex_none().flex().flex_row_reverse().items_center().px(t.s(4.)).rounded_full().bg(bg).border_1().border_color(bd)
        .when(on, |d| d.justify_end()).cursor_pointer().child(div().size(knob).rounded_full().bg(kc))
}

fn setting(t: &Theme, ico: &str, title: &str) -> Div {
    row(t, 16.).h(t.s(72.)).child(icon_circle(t, ico, 40., t.chip, t.ink))
        .child(div().flex_1().text_size(t.s(18.)).font_weight(FontWeight::BOLD).child(title.to_string()))
}

fn player_tile(t: &Theme, p: (&str, &str, bool, bool), i: usize, kick: bool) -> Div {
    let (name, status, online, host) = p;
    let small = |n: &str| icon_circle(t, n, 36., rgba(0xFFFFFF29), rgb(0xFFFFFF));
    row(t, 16.).h(t.s(96.)).px(t.s(20.)).rounded(t.s(36.)).bg(t.tile()).text_color(rgb(0xFFFFFF)).when(!online, |d| d.opacity(0.55))
        .child(avatar(t, HUES[i % 5], 56.))
        .child(div().flex().flex_col().items_end()
            .child(div().text_size(t.s(26.)).font_weight(FontWeight::EXTRA_BOLD).child(tx(name)))
            .child(row(t, 6.).text_size(t.s(15.)).font_weight(FontWeight::SEMIBOLD).child(div().size(t.s(8.)).rounded_full().bg(if online { t.online } else { t.mute })).child(tx(status))))
        .child(div().flex_1())
        .when(online, |d| d.child(small("mic")))
        .when(kick && !host, |d| d.child(small("x")))
}

fn empty_seat(t: &Theme) -> Div {
    row(t, 8.).h(t.s(96.)).justify_center().rounded(t.s(36.)).border_2().border_dashed().border_color(t.line)
        .text_color(t.mute).font_weight(FontWeight::BOLD).text_size(t.s(16.)).child(icon(t, "plus", 24., t.mute)).child(tx("مقعد فارغ"))
}

pub fn view(root: &Root, t: &Theme, cx: &mut Context<Root>) -> Div {
    let st = &root.lobby;
    let is_host = true; // TODO: from room state
    let start = cx.listener(|this: &mut Root, _: &ClickEvent, _w, cx| this.start_lobby_game(cx));
    let leave = cx.listener(|this: &mut Root, _: &ClickEvent, _w, cx| { this.screen = Screen::Home; cx.notify(); });
    let minus = cx.listener(|this: &mut Root, _: &ClickEvent, _w, cx| { this.lobby.turn_min = this.lobby.turn_min.saturating_sub(1).max(1); cx.notify(); });
    let plus = cx.listener(|this: &mut Root, _: &ClickEvent, _w, cx| { this.lobby.turn_min = (this.lobby.turn_min + 1).min(5); cx.notify(); });
    let tog_ai = cx.listener(|this: &mut Root, _: &ClickEvent, _w, cx| { this.lobby.vs_ai = !this.lobby.vs_ai; cx.notify(); });
    let tog_ext = cx.listener(|this: &mut Root, _: &ClickEvent, _w, cx| { this.lobby.extended = !this.lobby.extended; cx.notify(); });

    let code = row(t, 8.).children(CODE.chars().map(|c| {
        div().flex_1().h(t.s(72.)).flex().items_center().justify_center().rounded(t.s(20.)).bg(t.field).border_1().border_color(t.line)
            .text_size(t.s(40.)).font_weight(FontWeight::BLACK).child(c.to_string())
    }));
    let left = div().w(t.s(480.)).flex_none().flex().flex_col().gap(t.s(24.))
        .child(panel(t).child(div().text_size(t.s(40.)).font_weight(FontWeight::EXTRA_BOLD).child(tx("الغرفة")))
            .child(div().text_color(t.mute).text_size(t.s(18.)).child(tx("كود الروم، شاركو مع صحابك"))).child(code)
            .child(row(t, 12.).justify_center().h(t.s(136.)).rounded(t.s(28.)).border_2().border_dashed().border_color(t.line).text_color(t.mute)
                .font_weight(FontWeight::BOLD).child(icon(t, "qr", 44., t.mute)).child(tx("كود QR"))) // TODO: render a real QR (qrcode crate -> image)
            .child(row(t, 16.).child(div().flex_1().child(button(t, "share", Kind::Primary, false, "share", "شارك")))
                .child(div().flex_1().child(button(t, "copy", Kind::Normal, false, "copy", "كوبي")))))
        .child(panel(t).py(t.s(24.)).rounded(t.s(36.)).child(div().text_size(t.s(28.)).font_weight(FontWeight::EXTRA_BOLD).child(tx("ضيف صاحب")))
            .child(row(t, 8.).child(chip(t, "ياسين +", false)).child(chip(t, "مريم +", false))))
        .child(div().flex_1())
        .child(button(t, "leave", Kind::Danger, true, "door", "اخرج من الغرفة").on_click(leave));

    let mut grid = div().flex().flex_row_reverse().flex_wrap().gap(t.s(16.)).mt(t.s(8.));
    let half = |d: Div| div().w(relative(0.495)).child(d);
    for (i, p) in PLAYERS.iter().enumerate() { grid = grid.child(half(player_tile(t, *p, i, is_host))); }
    for _ in PLAYERS.len()..6 { grid = grid.child(half(empty_seat(t))); }

    let stepper = |t: &Theme| row(t, 8.)
        .child(div().id("tplus").size(t.s(40.)).rounded_full().bg(t.chip).flex().items_center().justify_center().cursor_pointer().on_click(plus).child(icon(t, "plus", 20., t.ink)))
        .child(div().w(t.s(36.)).text_center().text_size(t.s(28.)).font_weight(FontWeight::EXTRA_BOLD).child(st.turn_min.to_string()))
        .child(div().id("tminus").size(t.s(40.)).rounded_full().bg(t.chip).flex().items_center().justify_center().cursor_pointer().on_click(minus).child(icon(t, "minus", 20., t.ink)));
    let line = |t: &Theme| div().h(px(1.5)).w_full().bg(t.line);

    let right = div().flex_1().flex().flex_col().gap(t.s(24.))
        .child(panel(t).child(row(t, 16.).child(div().text_size(t.s(40.)).font_weight(FontWeight::EXTRA_BOLD).child(tx("اللاعبين")))
                .child(chip(t, &format!("{} / 6", PLAYERS.len()), true)).child(div().flex_1()).child(chip(t, "نستنا لاعبين", false)))
            .child(grid))
        .child(panel(t).py(t.s(8.)).gap(px(0.)).rounded(t.s(36.))
            .child(setting(t, "clock", "وقت الدور (دقائق)").child(stepper(t))).child(line(t))
            .child(setting(t, "robot", "اللعب ضد الذكاء الاصطناعي").child(toggle(t, "t-ai", st.vs_ai).on_click(tog_ai))).child(line(t))
            .child(setting(t, "trophy", "كول وبوّع Extended (14 فرنك)").child(toggle(t, "t-ext", st.extended).on_click(tog_ext))))
        .child(div().flex_1())
        .when(is_host, |d| d.child(button(t, "start", Kind::Primary, true, "play", "ابدأ اللعبة").on_click(start)))
        .children(root.home_error.iter().map(|error| div().text_color(t.danger).text_size(t.s(15.)).child(tx(error))));

    div().size_full().flex().flex_row_reverse().gap(t.s(24.)).child(left).child(right)
}
