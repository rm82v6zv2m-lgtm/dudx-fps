use super::game_window::GameWindow;
use glam::IVec2;
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

/// Makes Wine attach our windows to the game's window anew.
///
/// Its Wayland driver does that only when a window is shown. If the game then goes from full screen into a window or
/// back, the picture that ours are attached to is gone, and they stay invisible until they are hidden and shown again.
#[derive(Default)]
pub struct Reattachment {
    last_look: Option<(Look, Instant)>,
    is_repeated: bool,
}

/// What changes about the game's window when it goes from full screen into a window or back.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    handle: HWND,
    style: i32,
    corner: IVec2,
    area_size: IVec2,
}

impl Reattachment {
    /// How long the game's window must stay the same before our windows are shown.
    const SETTLE_TIME: Duration = Duration::from_secs(1);
    /// When they are attached once more, in case the game took longer to make its new picture.
    const REPEAT_AFTER: Duration = Duration::from_secs(6);

    /// Returns whether our windows have to be hidden now. Call it in each update.
    pub fn needs_hidden(&mut self, game_window: &GameWindow, now: Instant) -> bool {
        let look = Look {
            handle: game_window.handle,
            style: unsafe { GetWindowLongW(game_window.handle, GWL_STYLE) },
            corner: game_window.corner,
            area_size: game_window.area_size,
        };
        let since = match self.last_look {
            Some((last, since)) if last == look => since,
            _ => {
                self.is_repeated = false;
                now
            }
        };
        self.last_look = Some((look, since));
        let age = now - since;
        let is_repeat = age >= Self::REPEAT_AFTER && !self.is_repeated;
        self.is_repeated |= is_repeat;
        age < Self::SETTLE_TIME || is_repeat
    }
}

#[test]
fn hides_after_each_change_and_once_more() {
    let mut game_window = GameWindow {
        handle: HWND::default(),
        corner: IVec2::ZERO,
        area_corner: IVec2::ZERO,
        area_size: IVec2::new(1280, 800),
        scale: 1.0,
    };
    let start = Instant::now();
    let mut reattachment = Reattachment::default();
    let mut hidden_at = |game_window: &GameWindow, tenths: std::ops::Range<u32>| -> Vec<u32> {
        let is_hidden = |tenth: &u32| {
            reattachment.needs_hidden(game_window, start + Duration::from_millis(100) * *tenth)
        };
        tenths.filter(is_hidden).collect()
    };
    let expected = |first: u32| (first..first + 10).chain([first + 60]).collect::<Vec<_>>();
    assert_eq!(hidden_at(&game_window, 0..200), expected(0));
    game_window.area_size.y -= 30;
    assert_eq!(hidden_at(&game_window, 200..400), expected(200));
}
