//! Tokens from design/tokens.json. Layout is authored at 1600x900 and multiplied by `scale` (see `s`).
use gpui::*;

#[derive(Clone, Copy)]
pub struct Theme {
    pub scale: f32,
    pub dark: bool,
    pub ink: Rgba,
    pub mute: Rgba,
    pub panel: Rgba,
    pub line: Rgba,
    pub ctrl: Rgba,
    pub ctrl_hover: Rgba,
    pub chip: Rgba,
    pub field: Rgba,
    pub primary: Rgba,
    pub on_primary: Rgba,
    pub danger: Rgba,
    pub online: Rgba,
    pub ring: Rgba,
    bg: (Rgba, Rgba),
    tile: (Rgba, Rgba),
}
impl Global for Theme {}

impl Theme {
    pub fn dark() -> Self {
        Self {
            scale: 1.0, dark: true,
            ink: rgb(0xF5F2EB), mute: rgb(0xA9B7AF),
            panel: rgba(0xFFFFFF0F), line: rgba(0xFFFFFF1F), ctrl: rgba(0xFFFFFF14), ctrl_hover: rgba(0xFFFFFF22),
            chip: rgba(0xFFFFFF1A), field: rgba(0x00000042),
            primary: rgb(0x457860), on_primary: rgb(0xFFFFFF), danger: rgb(0xB85244), online: rgb(0x7ED3A6), ring: rgb(0xDCAE42),
            bg: (rgb(0x151413), rgb(0x0F1A15)), tile: (rgb(0x2F5443), rgb(0x1B2D23)),
        }
    }
    pub fn light() -> Self {
        Self {
            dark: false,
            ink: rgb(0x1A0F14), mute: rgb(0x6A5A62),
            panel: rgba(0xFFFFFF9E), line: rgba(0xFFFFFFF2), ctrl: rgba(0xFFFFFFCC), ctrl_hover: rgba(0xFFFFFFE6),
            chip: rgba(0x1A0F1412), field: rgba(0xFFFFFFEB),
            primary: rgb(0xC418B4), ring: rgb(0xC418B4), bg: (rgb(0xEFE2F4), rgb(0xDDEBF6)), tile: (rgb(0xFCD9C6), rgb(0xD9683A)),
            ..Self::dark()
        }
    }
    /// Design px -> real px.
    pub fn s(&self, v: f32) -> Pixels { px(v * self.scale) }
    /// Linear part of the background only: GPUI has no radial gradients (spike item 3; bake a PNG if needed).
    pub fn bg(&self) -> Background { linear_gradient(135., linear_color_stop(self.bg.0, 0.), linear_color_stop(self.bg.1, 1.)) }
    pub fn tile(&self) -> Background { linear_gradient(180., linear_color_stop(self.tile.0, 0.), linear_color_stop(self.tile.1, 1.)) }
    pub fn shadow(&self) -> Vec<BoxShadow> {
        vec![BoxShadow { color: hsla(0., 0., 0., if self.dark { 0.4 } else { 0.12 }), offset: point(px(0.), self.s(18.)), blur_radius: self.s(50.), spread_radius: px(0.), inset: false }]
    }
}
