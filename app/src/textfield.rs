//! Minimal single-line text field: focus + key_char typing + backspace. No IME, selection, paste or caret movement yet.
use crate::{rtl::tx, theme::Theme};
use gpui::{prelude::*, *};

pub struct TextField { pub value: String, placeholder: &'static str, max: usize, upper: bool, center: bool, focus: FocusHandle }

impl TextField {
    pub fn new(cx: &mut Context<Self>, value: &str, placeholder: &'static str, max: usize, upper: bool, center: bool) -> Self {
        Self { value: value.to_string(), placeholder, max, upper, center, focus: cx.focus_handle() }
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = *cx.global::<Theme>();
        let focused = self.focus.is_focused(window);
        let empty = self.value.is_empty();
        div().id("textfield").track_focus(&self.focus).flex().flex_row_reverse().items_center().h(t.s(64.)).w_full().px(t.s(28.)).rounded(t.s(32.))
            .bg(t.field).border_1().border_color(if focused { t.ring } else { t.line }).text_size(t.s(20.)).font_weight(FontWeight::BOLD).cursor_text()
            .when(self.center, |d| d.justify_center())
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| window.focus(&this.focus, cx)))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _w, cx| {
                let k = &ev.keystroke;
                if k.key == "backspace" { this.value.pop(); }
                else if !k.modifiers.control && !k.modifiers.platform {
                    if let Some(s) = &k.key_char {
                        for ch in s.chars().filter(|c| !c.is_control()) {
                            if this.value.chars().count() < this.max { this.value.push(if this.upper { ch.to_ascii_uppercase() } else { ch }); }
                        }
                    }
                }
                cx.notify();
            }))
            .child(div().text_color(if empty { t.mute } else { t.ink }).child(tx(if empty { self.placeholder } else { &self.value })))
            .when(focused, |d| d.child(div().w(px(2.)).h(t.s(28.)).mx(t.s(3.)).bg(t.ring)))
    }
}
