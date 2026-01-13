use std::fs::File;
use std::os::windows::io::FromRawHandle;
use std::process::Command;
use winapi::um::consoleapi::AllocConsole;
use winapi::um::fileapi::CreateFileA;
use winapi::um::fileapi::OPEN_EXISTING;
use winapi::um::winnt::GENERIC_WRITE;

pub unsafe fn setup_console() {
    unsafe {
        AllocConsole();

        let handle = CreateFileA(
            b"CONOUT$\0".as_ptr() as *const i8,
            GENERIC_WRITE,
            0,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );

        if handle != winapi::um::handleapi::INVALID_HANDLE_VALUE {
            let _ = File::from_raw_handle(handle);
        }
    }
}

pub fn clear_screen() {
    Command::new("cmd").args(&["/C", "cls"]).status().unwrap();
}
