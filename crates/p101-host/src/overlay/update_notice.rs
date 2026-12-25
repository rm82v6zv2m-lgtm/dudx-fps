use super::{
    IS_DECK, Overlay,
    canvas::{Canvas, CanvasStyle},
    game_window::GameWindow,
    movable_window::MovableWindow,
    placement::Placement,
    reattachment::Reattachment,
};
use glam::Vec2;
use p101_hooks::Session;
use std::{
    io,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
use windows::core::Result;

/// Tells the player that performance_101 is off because it does not fit this version of the game.
///
/// It shows when everything else is shut down already, so its thread belongs to no session and ends by itself.
pub struct UpdateNotice {
    window: MovableWindow,
    /// How long the notice was visible so far.
    shown: Duration,
    /// The last update, if the notice is visible.
    last_update: Option<Instant>,
}

impl UpdateNotice {
    pub const STYLE: CanvasStyle = CanvasStyle {
        is_animated: false,
        size: Vec2::new(480.0, 64.0),
        font: "Arial",
        text_size: 20.0,
        letter_spacing: 0.0,
    };
    /// How long the notice is shown. Time in which another window is in front does not count.
    pub const TIME: Duration = Duration::from_secs(20);

    const LINES: [&str; 2] = [
        "DUDX FPS is off: mod update required",
        "This game version needs a new version of the mod",
    ];
    const OPACITY: u8 = 235;

    /// Starts the thread that waits for the game's window and shows the notice.
    pub fn start() -> io::Result<()> {
        Session::thread("update notice").spawn(Self::run).map(drop)
    }

    fn run() {
        let mut reattachment = Reattachment::default();
        let mut notice = None;
        loop {
            thread::sleep(Overlay::UPDATE_PERIOD);
            let Some(game_window) = GameWindow::in_foreground() else {
                notice.as_mut().map(Self::hide);
                continue;
            };
            let now = Instant::now();
            if IS_DECK && reattachment.needs_hidden(&game_window, now) {
                notice.as_mut().map(Self::hide);
                continue;
            }
            let shown = match &mut notice {
                Some(notice) => Self::update(notice, &game_window, now),
                None => Self::new().and_then(|new| notice.insert(new).update(&game_window, now)),
            };
            if !shown.unwrap_or(false) {
                return;
            }
        }
    }

    pub fn new() -> Result<Self> {
        let window = MovableWindow::new(&Self::STYLE, PathBuf::new(), Placement::TOP_CENTER)?;
        Ok(Self {
            window,
            shown: Duration::ZERO,
            last_update: None,
        })
    }

    pub fn hide(&mut self) {
        self.last_update = None;
        self.window.hide();
    }

    /// Shows the notice over the game. Returns whether its time is not over yet.
    pub fn update(&mut self, game_window: &GameWindow, now: Instant) -> Result<bool> {
        if let Some(last) = self.last_update.replace(now) {
            self.shown += now - last;
        }
        if self.shown >= Self::TIME {
            self.hide();
            return Ok(false);
        }
        self.window.update(game_window, Self::draw)?;
        Ok(true)
    }

    pub fn draw(canvas: &mut Canvas) {
        for (line, baseline) in Self::LINES.into_iter().zip([26.0, 52.0]) {
            canvas.move_to(Vec2::new(12.0, baseline));
            canvas.draw_text(line, Self::OPACITY);
        }
    }

    #[cfg(test)]
    pub fn window(&self) -> &MovableWindow {
        &self.window
    }
}
