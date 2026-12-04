mod arabic_forms;
mod assets;
mod game;
mod home;
mod lobby;
mod rtl;
mod sheets;
mod strings;
mod table;
mod textfield;
mod theme;
mod ui;

use coup_net::RoomSettings;
use coup_presenter::{Nav, TableVm, UiAction};
use gpui::{prelude::*, *};
use std::borrow::Cow;
use textfield::TextField;
use theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen { Home, Lobby, Table }

pub struct Root {
    pub screen: Screen,
    pub lobby: lobby::LobbyState,
    pub game: Option<game::GameSession>,
    pub leave_confirm: bool,
    pub home_error: Option<String>,
    pub name: Entity<TextField>,
    pub code: Entity<TextField>,
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // One uniform scale from the 1600x900 design size (DESIGN_SPEC section 2). Stored in the global so child entities (text fields) see it.
        let vp = window.viewport_size();
        let scale = (f32::from(vp.width) / 1600.).min(f32::from(vp.height) / 900.);
        cx.update_global::<Theme, _>(|t, _| t.scale = scale);
        let t = *cx.global::<Theme>();
        let body = match self.screen {
            Screen::Home => home::view(self, &t, cx),
            Screen::Lobby => lobby::view(self, &t, cx),
            Screen::Table => table::view(self, &t, cx),
        };
        div().size_full().bg(t.bg()).font_family("Cairo").text_color(t.ink).flex().justify_center().items_center()
            .child(div().w(px(1600. * scale)).h(px(900. * scale)).p(t.s(32.)).child(body))
    }
}

impl Root {
    fn player_name(&self, cx: &App) -> String {
        let typed = self.name.read(cx).value.trim().to_owned();
        if typed.is_empty() { strings::DEFAULT_NAME.to_owned() } else { typed }
    }

    /// Home: "play vs AI".
    pub fn start_quick_game(&mut self, cx: &mut Context<Self>) {
        let name = self.player_name(cx);
        self.start_named_quick(name, cx);
    }

    fn start_named_quick(&mut self, name: String, cx: &mut Context<Self>) {
        let session = game::GameSession::quick(&name);
        self.begin(session, cx);
    }

    // STAGE 4: replaced by the real room start.
    pub fn start_lobby_game(&mut self, cx: &mut Context<Self>) {
        let name = self.player_name(cx);
        let settings = RoomSettings {
            turn_minutes: self.lobby.turn_min,
            extended: self.lobby.extended,
            fill_bots: true,
        };
        let session = game::GameSession::configured(&name, settings);
        self.begin(session, cx);
    }

    fn begin(&mut self, session: Result<game::GameSession, String>, cx: &mut Context<Self>) {
        match session {
            Ok(mut game) => {
                game.start_polling(cx);
                self.game = Some(game);
                self.screen = Screen::Table;
                self.home_error = None;
                self.leave_confirm = false;
            }
            Err(error) => {
                eprintln!("coup: could not start a game: {error}");
                self.home_error = Some(strings::START_FAILED.to_owned());
            }
        }
        cx.notify();
    }

    /// View-model for this frame; `None` when there is no running game.
    pub fn table_vm(&mut self) -> Option<TableVm> {
        self.game.as_mut().and_then(|game| game.table_vm())
    }

    /// Every tap on the Table arrives here as a `UiAction`.
    pub fn on_ui(&mut self, action: UiAction, cx: &mut Context<Self>) {
        let nav = self.game.as_ref().and_then(|game| game.nav(&action));
        match nav {
            Some(Nav::NewGame) => {
                let name = self.game.as_ref().map_or_else(|| strings::DEFAULT_NAME.to_owned(), |game| game.name.clone());
                self.stop_game();
                self.start_named_quick(name, cx);
                if self.game.is_none() {
                    self.screen = Screen::Home;
                    cx.notify();
                }
            }
            Some(Nav::Home) => self.go_home(cx),
            None => {
                if let Some(game) = self.game.as_mut() {
                    game.dispatch(action, cx);
                }
            }
        }
    }

    pub fn request_leave(&mut self, cx: &mut Context<Self>) {
        self.leave_confirm = true;
        cx.notify();
    }

    pub fn cancel_leave(&mut self, cx: &mut Context<Self>) {
        self.leave_confirm = false;
        cx.notify();
    }

    pub fn confirm_leave(&mut self, cx: &mut Context<Self>) {
        self.go_home(cx);
    }

    /// Closes the room, drops the game (which stops its timer) and shows Home.
    pub fn go_home(&mut self, cx: &mut Context<Self>) {
        self.stop_game();
        self.leave_confirm = false;
        self.screen = Screen::Home;
        cx.notify();
    }

    fn stop_game(&mut self) {
        if let Some(mut game) = self.game.take() {
            game.close();
        }
    }

    pub fn poll_game(&mut self, cx: &mut Context<Self>) {
        if let Some(game) = self.game.as_mut() {
            game.poll(cx);
        }
    }
}

fn main() {
    let assets = assets::Assets::locate();
    let font_dir = assets.0.join("fonts");
    gpui_platform::application().with_assets(assets).run(move |cx: &mut App| {
        // Spike 1/5: Cairo embedding + Arabic shaping.
        let fonts: Vec<Cow<'static, [u8]>> = ["Medium", "SemiBold", "Bold", "ExtraBold", "Black"]
            .iter().filter_map(|w| std::fs::read(font_dir.join(format!("Cairo-{w}.ttf"))).ok()).map(Cow::Owned).collect();
        cx.text_system().add_fonts(fonts).expect("load Cairo");
        cx.set_global(Theme::dark());
        let bounds = Bounds::centered(None, size(px(1600.), px(900.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1280.), px(720.))),
                titlebar: Some(TitlebarOptions { title: Some("كول وبوّع".into()), ..Default::default() }),
                ..Default::default()
            },
            |_, cx| {
                let name = cx.new(|cx| TextField::new(cx, "", "اسمك", 20, false, false));
                let code = cx.new(|cx| TextField::new(cx, "", "ABCD12", 6, true, true));
                cx.new(|_| Root {
                    screen: Screen::Home,
                    lobby: Default::default(),
                    game: None,
                    leave_confirm: false,
                    home_error: None,
                    name,
                    code,
                })
            },
        ).unwrap();
        cx.activate(true);
    });
}
