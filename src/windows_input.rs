use winapi::{shared::{minwindef::WPARAM, windef::HWND}, um::winuser::{PostMessageW, SetForegroundWindow, WA_ACTIVE, WM_ACTIVATE}};

use crate::render_gui::GAME_HWND;
use std::{sync::atomic::{AtomicBool, Ordering}, thread, time::Duration};

static MOUSE_ENABLED: AtomicBool = AtomicBool::new(false);
static CLICK_DURATION_MS: u64 = 5;

pub fn set_mouse_enabled(is_enabled: bool)
{
    MOUSE_ENABLED.store(is_enabled, Ordering::SeqCst);
}

pub fn click_at(x_raw: i32, y_raw: i32) {
    unsafe {

        if !(MOUSE_ENABLED.load(Ordering::SeqCst) == true)
        {
            return;
        }

        let client_x = x_raw;
        let client_y = y_raw;

        let packed_lparam: isize = ((client_y as u32) << 16 | (client_x as u32)) as isize;

        let hwnd: HWND = GAME_HWND.unwrap();
        
        PostMessageW(hwnd, WM_ACTIVATE, WA_ACTIVE as WPARAM, 0);

        winapi::um::winuser::PostMessageW(
            hwnd,
            winapi::um::winuser::WM_LBUTTONDOWN,
            0,
            packed_lparam
        );  

        thread::sleep(Duration::from_millis(CLICK_DURATION_MS));

        winapi::um::winuser::PostMessageW(
            hwnd,
            winapi::um::winuser::WM_LBUTTONUP,
            0,
            packed_lparam
        );
    }
}
