use super::{
    IS_DECK, Overlay,
    canvas::{Canvas, CanvasStyle},
    fps_display::FpsDisplay,
    frame_times::FrameTimes,
    game_window::GameWindow,
    message_hook::{MessageHook, MouseEvent},
    movable_window::MovableWindow,
    placement::Placement,
    update_notice::UpdateNotice,
    watermark::Watermark,
};
use glam::{IVec2, ivec2};
use std::{
    fs, iter,
    path::PathBuf,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::*, Graphics::Gdi::InvalidateRect, System::SystemServices::MK_LBUTTON,
    UI::WindowsAndMessaging::*,
};
use windows::core::w;

/// Held by each test that makes a [`MessageHook`], because only one may live at a time.
static MESSAGE_HOOK_LOCK: Mutex<()> = Mutex::new(());

fn game_window(area_corner: IVec2, area_size: IVec2, scale: f32) -> GameWindow {
    GameWindow {
        handle: HWND::default(),
        corner: IVec2::ZERO,
        area_corner,
        area_size,
        scale,
    }
}

fn assert_draws_within(style: &CanvasStyle, scale: f32, draw: impl FnOnce(&mut Canvas)) {
    let mut canvas = Canvas::new(style, scale).unwrap();
    canvas.redraw(draw);
    let width = canvas.size().x as usize;
    let rows: Vec<&[u32]> = canvas.pixels().chunks(width).collect();
    let is_lit = |pixel: &u32| *pixel & 0x00FF_FFFF != 0;
    let is_drawn = |part: &[&[u32]]| part.iter().any(|row| row.iter().any(is_lit));
    let (upper, lower) = rows.split_at(rows.len() / 2);
    assert!(is_drawn(upper) && is_drawn(lower));
    let sides = rows.iter().flat_map(|row| [&row[0], &row[width - 1]]);
    let mut edges = sides.chain(rows[0]).chain(rows[rows.len() - 1]);
    assert!(!edges.any(is_lit));
}

#[test]
fn draws_everything_within_its_window() {
    const HOUR: u64 = 3_600_000;
    let mut display = FpsDisplay::default();
    let slow_frames = [7, 200, HOUR, 9, 40, 80, 7].map(Duration::from_millis);
    let short_frames = iter::repeat_n(Duration::from_micros(500), 1000);
    for frame_time in slow_frames.into_iter().chain(short_frames) {
        display.update(FrameTimes::with_extra_frame(frame_time));
    }
    for scale in [1.0, 4.0 / 3.0, 2.0] {
        assert_draws_within(&FpsDisplay::STYLE, scale, |canvas| {
            display.draw(canvas, 144);
        });
        assert_draws_within(&Watermark::STYLE, scale, Watermark::draw);
        assert_draws_within(&UpdateNotice::STYLE, scale, UpdateNotice::draw);
    }
}

#[test]
fn follows_game_and_stays_visible() {
    let style = &Watermark::STYLE;
    let mut window = MovableWindow::new(style, PathBuf::new(), Placement::TOP_CENTER).unwrap();
    let handle = window.handle();
    let is_visible = || unsafe { IsWindowVisible(handle) }.as_bool();
    let mut was_visible_at_redraw = Vec::new();
    for (left, game_width, scale) in [
        (-20_000, 1000, 1.0),
        (-19_000, 600, 1.0),
        (-19_000, 600, 2.0),
        (-19_000, 600, 2.0001),
    ] {
        let game = game_window(ivec2(left, -20_000), ivec2(game_width, 500), scale);
        let draw = |_: &mut _| was_visible_at_redraw.push(is_visible());
        window.update(&game, draw).unwrap();
        let mut area = RECT::default();
        unsafe { GetWindowRect(handle, &mut area) }.unwrap();
        let width = area.right - area.left;
        assert_eq!(width, (style.size.x * scale) as i32);
        assert_eq!(area.left, left + (game_width - width) / 2);
        assert!(is_visible());
        assert_ne!(unsafe { GetForegroundWindow() }, handle);
    }
    assert_eq!(was_visible_at_redraw, [false, true, true, true]);
}

#[test]
fn watermark_stays_visible_when_fps_toggles() {
    let _lock = MESSAGE_HOOK_LOCK
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let game = game_window(IVec2::splat(-20_000), ivec2(1000, 500), 1.0);
    let folder = tempfile::tempdir().unwrap();
    let mut overlay = Overlay::new(&game, folder.path()).unwrap();
    let is_visible = |window: &MovableWindow| unsafe { IsWindowVisible(window.handle()) }.as_bool();
    let watermark = (!cfg!(feature = "no-watermark")).then_some(true);
    let start = Instant::now();
    for is_fps_hidden in [true, false, true, false] {
        overlay.update_windows(&game, is_fps_hidden, start).unwrap();
        assert_eq!(is_visible(&overlay.fps_window), !is_fps_hidden);
        assert_eq!(overlay.watermark_window.as_ref().map(is_visible), watermark);
    }
    let end = start + Overlay::WATERMARK_TIME;
    overlay.update_windows(&game, true, end).unwrap();
    let is_watermark_visible = overlay.watermark_window.as_ref().map(is_visible);
    assert_eq!(is_watermark_visible, watermark.map(|_| !IS_DECK));
}

#[test]
fn update_notice_goes_after_its_time() {
    let game = game_window(IVec2::splat(-20_000), ivec2(1280, 800), 1.0);
    let mut notice = UpdateNotice::new().unwrap();
    let handle = notice.window().handle();
    let is_visible = || unsafe { IsWindowVisible(handle) }.as_bool();
    let start = Instant::now();
    let mut update = |seconds| {
        let now = start + Duration::from_secs(seconds);
        notice.update(&game, now).unwrap()
    };
    assert!(update(0) && update(10) && is_visible());
    notice.hide();
    assert!(!is_visible());
    let mut update = |seconds| {
        let now = start + Duration::from_secs(seconds);
        notice.update(&game, now).unwrap()
    };
    assert!(update(100) && update(109) && is_visible());
    assert!(!update(110));
    assert!(!is_visible());
}

#[test]
fn request_to_paint_is_answered_once() {
    let (flags, class) = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"));
    let style = WS_POPUP | WS_VISIBLE;
    let create = || unsafe {
        CreateWindowExW(
            flags, class, None, style, 0, 0, 1, 1, None, None, None, None,
        )
    };
    let handle = create().unwrap();
    let mut message = MSG::default();
    let mut asks_to_paint = || {
        let found = unsafe { PeekMessageW(&mut message, Some(handle), 0, 0, PM_NOREMOVE) };
        found.as_bool() && message.message == WM_PAINT
    };
    let _ = unsafe { InvalidateRect(Some(handle), None, false) };
    assert!(asks_to_paint());
    assert!(MouseEvent::next(handle).is_none());
    assert!(!asks_to_paint());
    unsafe { DestroyWindow(handle) }.unwrap();
}

#[test]
fn drag_moves_and_click_enlarges() {
    const HELD: usize = MK_LBUTTON.0 as usize;
    let _lock = MESSAGE_HOOK_LOCK
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let style = &Watermark::STYLE;
    let size = style.size.as_ivec2();
    let game = game_window(IVec2::splat(-20_000), ivec2(1000, 500), 1.0);
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("watermark.txt");
    let saved = || Placement::load(&file).map(|saved| (saved.corner(&game, size), saved.scale));
    let new_window = |file| MovableWindow::new(style, file, Placement::TOP_CENTER).unwrap();
    let (mut window, window_of_game) = (new_window(file.clone()), new_window(PathBuf::new()));
    let game_handle = window_of_game.handle();
    let _message_hook = MessageHook::new([HWND::default(), window.handle()], game_handle);
    let reaches_game = |message, held, cursor: IVec2| {
        let position = LPARAM((cursor.y as isize) << 16 | cursor.x as u16 as isize);
        let handle = Some(game_handle);
        let mut received = MSG::default();
        let mut receive = |removal| unsafe {
            assert!(PeekMessageW(&mut received, handle, message, message, removal).as_bool());
            received.message == message
        };
        unsafe { PostMessageW(handle, message, WPARAM(held), position) }.unwrap();
        assert!(receive(PM_NOREMOVE));
        receive(PM_REMOVE)
    };
    let press_reaches_game = |cursor| reaches_game(WM_LBUTTONDOWN, HELD, cursor);
    let release_reaches_game = |cursor| reaches_game(WM_LBUTTONUP, 0, cursor);
    let start = Placement::TOP_CENTER.corner(&game, size);
    let (thrown, dragged, elsewhere) = (start + 10, start + ivec2(-12, 5), start + 300);

    assert!(press_reaches_game(start));
    assert!(release_reaches_game(start));
    window.update(&game, |_| ()).unwrap();
    assert_eq!(saved(), None);

    assert!(!press_reaches_game(start));
    assert!(reaches_game(WM_MOUSEMOVE, HELD, thrown));
    assert!(!release_reaches_game(thrown));
    window.update(&game, |_| ()).unwrap();
    assert_eq!(saved(), Some((thrown, 1.0)));

    assert!(!press_reaches_game(thrown));
    window.take_mouse_events(&game);
    for _ in 0..2 {
        window.move_press(&game, dragged);
    }
    assert_eq!(saved(), Some((thrown, 1.0)));
    assert!(reaches_game(WM_MOUSEMOVE, 0, elsewhere));
    window.update(&game, |_| ()).unwrap();
    assert_eq!(saved(), Some((dragged, 1.0)));

    assert!(press_reaches_game(elsewhere));
    assert!(release_reaches_game(dragged));
    assert!(!press_reaches_game(dragged));
    window.take_mouse_events(&game);
    assert_eq!(saved(), Some((dragged, 1.0)));
    assert!(!release_reaches_game(dragged + 3));
    window.update(&game, |_| ()).unwrap();
    assert_eq!(saved(), Some((dragged, 1.5)));

    for message in [WM_MOUSEMOVE, WM_NCLBUTTONUP, WM_NCLBUTTONDOWN] {
        assert!(!press_reaches_game(dragged));
        assert!(reaches_game(message, 0, elsewhere));
        assert!(release_reaches_game(elsewhere));
        window.update(&game, |_| ()).unwrap();
        assert_eq!(saved(), Some((dragged, 1.5)));
    }

    assert!(!press_reaches_game(dragged));
    window.hide();
    assert!(!release_reaches_game(elsewhere));
    assert!(press_reaches_game(dragged));
    window.update(&game, |_| ()).unwrap();
    assert_eq!(saved(), Some((dragged, 1.5)));

    window.begin_press(&game, dragged);
    window.move_press(&game, start - 5000);
    assert_eq!(saved(), Some((dragged, 1.5)));
    window.hide();
    assert_eq!(fs::read_to_string(&file).unwrap(), "0 0 1.5");
}
