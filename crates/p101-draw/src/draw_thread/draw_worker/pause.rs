//! Short waits of the draw thread.

use p101_hooks::LoadedModule;
use std::{ffi::c_char, sync::LazyLock, thread, time::Duration};
use windows::core::h;

/// How long one pause sleeps on the Deck.
const SLEEP: Duration = Duration::from_micros(100);

/// Whether pauses sleep. Only Wine keeps so short a time, Windows makes 15 ms of it.
static SLEEPS: LazyLock<bool> = LazyLock::new(|| cfg!(feature = "deck") && is_wine());

/// Lets other threads run, in a loop that waits for something that may come any moment, but at most for this time.
///
/// On the Deck it sleeps for a moment instead of only yielding. Processor and GPU share 15 W there, and a loop that
/// yields all the time takes power that the GPU needs.
pub fn pause(left: Duration) {
    if left > 2 * SLEEP && *SLEEPS {
        sleep_briefly();
    } else {
        thread::yield_now();
    }
}

fn is_wine() -> bool {
    type GetVersion = unsafe extern "C" fn() -> *const c_char;
    let ntdll = LoadedModule::load(h!("ntdll.dll"));
    ntdll.is_ok_and(|ntdll| unsafe { ntdll.function::<GetVersion>("wine_get_version") }.is_ok())
}

/// Sleeps without a timer object, for which Wine would ask its server each time.
fn sleep_briefly() {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtDelayExecution(is_alertable: u8, time: *const i64) -> i32;
    }
    /// Counted in 100 ns. Negative, because it starts now.
    const TIME: i64 = -(SLEEP.as_nanos() as i64 / 100);
    unsafe { NtDelayExecution(0, &TIME) };
}
