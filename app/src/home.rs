use crate::{rtl::tx, ui::*, Root, Screen, theme::Theme};
use gpui::{prelude::*, *};

pub fn view(root: &Root, t: &Theme, cx: &mut Context<Root>) -> Div {
    let start_ai = cx.listener(|this: &mut Root, _: &ClickEvent, _w, cx| this.start_quick_game(cx));
    let go_lobby = cx.listener(|this: &mut Root, _: &ClickEvent, _w, cx| { this.screen = Screen::Lobby; cx.notify(); });
    let go_lobby2 = cx.listener(|this: &mut Root, _: &ClickEvent, _w, cx| { this.screen = Screen::Lobby; cx.notify(); });

    let hero = div().w(t.s(560.)).flex_none().flex().flex_col().overflow_hidden().rounded(t.s(44.)).bg(t.panel).border_1().border_color(t.line).shadow(t.shadow())
        .child(div().flex().flex_col().items_end().gap(t.s(16.)).p(t.s(40.)).pb(px(0.))
            .child(avatar(t, HUES[1], 72.))
            .child(div().text_size(t.s(72.)).font_weight(FontWeight::BLACK).line_height(relative(1.1)).child(tx("كول وبوّع")))
            .child(div().text_size(t.s(18.)).text_color(t.mute).child(tx("استنى دورك، كول، وبوّع كان تنجم.")))
            .child(div().flex().flex_col().gap(t.s(16.)).w_full().mt(t.s(16.))
                .child(button(t, "ai", Kind::Primary, true, "robot", "العب ضد الذكاء الاصطناعي").on_click(start_ai))
                .child(button(t, "guide", Kind::Normal, false, "book", "دليل اللعب"))
                .child(button(t, "settings", Kind::Normal, false, "gear", "الإعدادات"))))
            .children(root.home_error.iter().map(|error| div().text_color(t.danger).text_size(t.s(15.)).child(tx(error))))
        // Fan is a pre-baked PNG (rotation + shadow); GPUI cannot rotate elements. Aspect 1250x720, bottom-aligned.
        .child(div().mt_auto().flex().justify_center().child(img("ui/fan.png").w(t.s(520.)).h(t.s(520. * 720. / 1250.))));

    let online = panel(t).flex_1().p(t.s(40.)).justify_center()
        .child(row(t, 16.)
            .child(icon_circle(t, "globe", 56., t.chip, t.ink))
            .child(div().text_size(t.s(40.)).font_weight(FontWeight::EXTRA_BOLD).child(tx("العب أونلاين")))
            .child(div().flex_1())
            .child(chip(t, "متصل", true)))
        .child(div().text_color(t.mute).text_size(t.s(18.)).child(tx("كل واحد يلعب من جهازو: كمبيوتر، تلفون ولا تابلات.")))
        .child(label(t, "اسمك في اللعبة"))
        .child(root.name.clone())
        .child(button(t, "create", Kind::Primary, true, "plus", "اعمل روم جديدة").on_click(go_lobby))
        .child(divider_label(t, "ولا ادخل لروم موجودة"))
        .child(row(t, 16.)
            .child(div().w(t.s(200.)).flex_none().child(button(t, "join", Kind::Normal, true, "door", "انضم").on_click(go_lobby2)))
            .child(div().flex_1().child(root.code.clone())));

    let friends = row(t, 12.).px(t.s(32.)).py(t.s(20.)).rounded(t.s(36.)).bg(t.panel).border_1().border_color(t.line)
        .child(div().text_size(t.s(16.)).text_color(t.mute).font_weight(FontWeight::SEMIBOLD).child(tx("صحابك المتصلين")))
        .children(["ياسين", "مريم", "وسيم"].iter().enumerate().map(|(i, n)| {
            row(t, 8.).h(t.s(40.)).pl(t.s(16.)).pr(t.s(4.)).rounded(t.s(20.)).bg(t.ctrl).border_1().border_color(t.line)
                .text_size(t.s(15.)).font_weight(FontWeight::BOLD).child(avatar(t, HUES[[0, 2, 3][i]], 32.)).child(tx(n))
        }))
        .child(div().flex_1())
        .child(chip(t, "+ زيد صاحب", false));

    div().size_full().flex().flex_row_reverse().gap(t.s(24.)).child(hero)
        .child(div().flex_1().flex().flex_col().gap(t.s(24.)).child(online).child(friends))
}
