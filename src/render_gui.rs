use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::sync::{Arc, Mutex, OnceLock};
use winapi::shared::minwindef::DWORD;
use winapi::shared::windef::RECT;
use winapi::um::processthreadsapi::OpenProcess;
use winapi::um::psapi::{EnumProcesses, GetModuleBaseNameW};
use winapi::um::winnt::{PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};
use winapi::um::winuser::{
    EnumWindows, FillRect, GetClientRect, GetWindowRect, GetWindowThreadProcessId, InvalidateRect,
    IsWindowVisible, MoveWindow,
};

use winapi::um::wingdi::{
    CreatePen, CreateSolidBrush, DeleteObject, PS_SOLID, RGB, Rectangle, SelectObject, SetBkColor,
    SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
};
use winapi::um::winuser::{
    CreateWindowExW, DispatchMessageW, GetMessageW, LWA_COLORKEY, MSG, RegisterClassW, SW_SHOW,
    SetLayeredWindowAttributes, ShowWindow, TranslateMessage, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use winapi::{
    shared::{
        minwindef::{LPARAM, LRESULT, UINT, WPARAM},
        windef::HWND,
    },
    um::{
        libloaderapi::GetModuleHandleA,
        winuser::{BeginPaint, DefWindowProcW, EndPaint, PostQuitMessage, WM_DESTROY, WM_PAINT},
    },
};

pub static OVERLAY_STATE: OnceLock<Arc<Mutex<OverlayState>>> = OnceLock::new();
pub static mut OVERLAY_HWND: Option<HWND> = None;
pub static mut GAME_HWND: Option<HWND> = None;
pub static mut GAME_RECT: Option<Mutex<RECT>> = None;

#[derive(Default)]
pub struct OverlayState {
    pub boxes: Vec<OverlayBox>,
    pub labels: Vec<OverlayLabel>,
    pub last_click: Option<(i32, i32)>
}

impl OverlayState {
    pub fn clear(&mut self) {
        self.boxes.clear();
        self.labels.clear();
    }

    pub fn store_last_click(&mut self, x: i32, y: i32) {
        self.last_click = Some((x,y));
    }
}

pub struct OverlayBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub struct OverlayLabel {
    pub x: f32,
    pub y: f32,
    pub text: String,
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                draw(&hdc);
                EndPaint(hwnd, &ps);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe fn find_window_by_pid(target_pid: DWORD) -> Option<HWND> {
    extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == *(lparam as *mut DWORD) && IsWindowVisible(hwnd) != 0 {
                let hwnd_ptr = (lparam as *mut DWORD).offset(1) as *mut HWND;
                *hwnd_ptr = hwnd;
                return 0;
            }
        }
        1
    }

    let mut pid_and_hwnd = [target_pid, 0];
    unsafe {
        EnumWindows(Some(enum_windows_proc), pid_and_hwnd.as_mut_ptr() as LPARAM);
    }

    let hwnd = pid_and_hwnd[1] as HWND;
    if hwnd.is_null() { None } else { Some(hwnd) }
}

pub unsafe fn update_gui_window_pos() {
    unsafe {
        if let Some(game_hwnd) = GAME_HWND
            && let Some(overlay_hwnd) = OVERLAY_HWND
        {
            let mut rect: RECT = std::mem::zeroed();

            if GetWindowRect(game_hwnd, &mut rect) != 0 {
                GAME_RECT = Some(Mutex::new(rect));
            }

            MoveWindow(
                overlay_hwnd,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                1,
            );
        }
    }
}

unsafe fn draw(hdc: &winapi::shared::windef::HDC) {
    unsafe {
        let mut rect = std::mem::zeroed();
        GetClientRect(OVERLAY_HWND.unwrap(), &mut rect);

        let clear_brush = CreateSolidBrush(RGB(0, 0, 0));
        FillRect(*hdc, &rect, clear_brush);
        DeleteObject(clear_brush as _);

        if let Some(state) = OVERLAY_STATE.get() {
            let state = state.lock().unwrap();

            if let Some((x, y)) = state.last_click {
                const SIZE: i32 = 8;
                let half_size = SIZE / 2;

                let yellow_brush = CreateSolidBrush(RGB(255, 255, 0));
                let yellow_pen = CreatePen(PS_SOLID as i32, 1, RGB(255, 255, 0));

                let old_brush = SelectObject(*hdc, yellow_brush as _);
                let old_pen = SelectObject(*hdc, yellow_pen as _);

                winapi::um::wingdi::Ellipse(
                    *hdc,
                    x - half_size,
                    y - half_size,
                    x + half_size,
                    y + half_size
                );

                SelectObject(*hdc, old_brush);
                SelectObject(*hdc, old_pen);
                DeleteObject(yellow_brush as _);
                DeleteObject(yellow_pen as _);
            }

            for b in &state.boxes {
                let pen = CreatePen(PS_SOLID as i32, 1, RGB(255, 0, 0));
                let old_pen = SelectObject(*hdc, pen as _);

                let null_brush =
                    winapi::um::wingdi::GetStockObject(winapi::um::wingdi::NULL_BRUSH as i32);
                let old_brush = SelectObject(*hdc, null_brush);

                Rectangle(
                    *hdc,
                    b.x as i32,
                    b.y as i32,
                    (b.x + b.width) as i32,
                    (b.y + b.height) as i32,
                );

                SelectObject(*hdc, old_pen);
                SelectObject(*hdc, old_brush);
                DeleteObject(pen as _);
            }

            SetTextColor(*hdc, RGB(0, 255, 0));
            SetBkMode(*hdc, TRANSPARENT as i32);
            SetBkColor(*hdc, TRANSPARENT);

            for l in &state.labels {
                let text = to_wstring(&l.text);
                TextOutW(
                    *hdc,
                    l.x as i32,
                    l.y as i32,
                    text.as_ptr(),
                    l.text.len() as i32,
                );
            }
        }
    }
}

pub unsafe fn init_overlay_state() {
    let state = OverlayState::default();
    OVERLAY_STATE.set(Arc::new(Mutex::new(state))).ok();
    unsafe {
        if let Some(hwnd) = OVERLAY_HWND {
            InvalidateRect(hwnd, std::ptr::null(), 1);
        }
    }
}

pub fn init_window() {
    unsafe {
        let target_exe = "popcapgame1.exe";

        let h_instance = GetModuleHandleA(std::ptr::null());
        let class_name = to_wstring("OverlayWindow");

        let wnd_class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: h_instance,
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };

        RegisterClassW(&wnd_class);

        if let Some(pid) = find_process_by_name(target_exe) {
            if let Some(game_hwnd) = find_window_by_pid(pid) {
                let mut rect: RECT = std::mem::zeroed();
                GetWindowRect(game_hwnd, &mut rect);

                let width = rect.right - rect.left;
                let height = rect.bottom - rect.top;

                let hwnd = CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST,
                    class_name.as_ptr(),
                    std::ptr::null(),
                    WS_POPUP,
                    rect.left,
                    rect.top,
                    width,
                    height,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    h_instance,
                    std::ptr::null_mut(),
                );

                OVERLAY_HWND = Some(hwnd);
                GAME_HWND = Some(game_hwnd);

                SetLayeredWindowAttributes(hwnd, RGB(0, 0, 0), 255, LWA_COLORKEY);
                ShowWindow(hwnd, SW_SHOW);

                let mut msg: MSG = std::mem::zeroed();

                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            } else {
                println!("Window not found for PID {}", pid);
            }
        } else {
            println!("Process '{}' not found", target_exe);
        }
    }
}

fn to_wstring(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn find_process_by_name(target_name: &str) -> Option<DWORD> {
    unsafe {
        let mut processes = [0u32; 1024];
        let mut bytes_returned = 0;

        if EnumProcesses(
            processes.as_mut_ptr(),
            std::mem::size_of_val(&processes) as u32,
            &mut bytes_returned,
        ) == 0
        {
            return None;
        }

        let count = bytes_returned as usize / std::mem::size_of::<DWORD>();

        for &pid in &processes[..count] {
            let handle = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
            if handle.is_null() {
                continue;
            }

            let mut name_buf = [0u16; 260];
            let name_len = GetModuleBaseNameW(
                handle,
                std::ptr::null_mut(),
                name_buf.as_mut_ptr(),
                name_buf.len() as u32,
            );

            if name_len > 0 {
                let name = OsString::from_wide(&name_buf[..name_len as usize])
                    .to_string_lossy()
                    .to_lowercase();

                if name == target_name.to_lowercase() {
                    return Some(pid);
                }
            }
        }

        None
    }
}
