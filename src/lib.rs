mod command_parser;
mod console;
mod entities;
mod global;
mod windows_input;
mod pointer_utility;
mod render_gui;

use std::{array, collections::BTreeMap, ffi::CStr, ptr::null_mut, sync::atomic::Ordering, thread::{self, sleep}, time::Duration};
use crossterm::{ event::EnableMouseCapture, execute, terminal::{EnterAlternateScreen, enable_raw_mode}, };
use ratatui::{ crossterm::event::{self, Event, KeyCode}, };
use serde_json::{Value, json};

use crate::{
    command_parser::parse_command,
    console::setup_console,
    entities::base_entity::{
        get_all_entity_list_pointer_chains, EntityArray, EntityList
    },
    global::GAME_OVER,
    global::GAME_PAUSED,
    pointer_utility::resolve_pointer_chain,
    render_gui::{init_overlay_state, update_gui_window_pos, OVERLAY_HWND, OVERLAY_STATE},
};

use winapi::{
    shared::winerror::ERROR_PIPE_CONNECTED,
    um::{
        errhandlingapi::GetLastError,
        fileapi::{ReadFile, WriteFile},
        handleapi::{CloseHandle, INVALID_HANDLE_VALUE},
        namedpipeapi::ConnectNamedPipe,
        winbase::{
            CreateNamedPipeA, PIPE_ACCESS_INBOUND, PIPE_ACCESS_OUTBOUND, PIPE_TYPE_BYTE, PIPE_WAIT,
        },
        winnt::HANDLE,
        winuser::InvalidateRect,
    },
};

pub const BASE_OFFSET: usize = 0x005E8F28;

fn start_pipe_server_input() {
    std::thread::spawn(|| unsafe {
        let input_pipe_name = b"\\\\.\\pipe\\InsaniquariumPipeIn\0";
        let input_pipe: HANDLE = CreateNamedPipeA(
            input_pipe_name.as_ptr() as *const i8,
            PIPE_ACCESS_INBOUND,
            PIPE_TYPE_BYTE | PIPE_WAIT,
            1,
            4096,
            4096,
            0,
            null_mut(),
        );

        if input_pipe == INVALID_HANDLE_VALUE {
            println!("Failed to create pipe");
            return;
        }

        println!("Waiting for client...");
        let connected = ConnectNamedPipe(input_pipe, null_mut());

        if connected == 0 {
            let err = GetLastError();
            if err != ERROR_PIPE_CONNECTED {
                println!("ConnectNamedPipe failed: {}", err);
                CloseHandle(input_pipe);
                return;
            }
        }

        loop {
            let mut buffer = [0u8; 4096];
            let mut bytes_read = 0;

            let success = ReadFile(
                input_pipe,
                buffer.as_mut_ptr() as *mut _,
                buffer.len() as u32,
                &mut bytes_read,
                null_mut(),
            );

            if success == 1 {
                let message = String::from_utf8_lossy(&buffer[..bytes_read as usize]);

                for line in message.lines() {
                    parse_command(&line);
                }
            }

            sleep(Duration::from_millis(50));
        }
    });
}

fn start_pipe_server() {
    thread::spawn(|| unsafe {
        let pipe_name = b"\\\\.\\pipe\\InsaniquariumPipe\0";
        let pipe: HANDLE = CreateNamedPipeA(
            pipe_name.as_ptr() as *const i8,
            PIPE_ACCESS_OUTBOUND,
            PIPE_TYPE_BYTE | PIPE_WAIT,
            1,
            4096,
            4096,
            0,
            null_mut(),
        );

        if pipe == INVALID_HANDLE_VALUE {
            println!("Failed to create pipe");
            return;
        }

        println!("Waiting for client...");
        let connected = ConnectNamedPipe(pipe, null_mut());

        if connected == 0 {
            let err = GetLastError();
            if err != ERROR_PIPE_CONNECTED {
                println!("ConnectNamedPipe failed: {}", err);
                CloseHandle(pipe);
                return;
            }
        }

        loop {
            let json = serialize_game_state();
            let mut written = 0;
            WriteFile(
                pipe,
                json.as_ptr() as *const _,
                json.len() as u32,
                &mut written,
                null_mut(),
            );
            sleep(Duration::from_millis(50));
        }
    });
}

pub fn serialize_game_state() -> String {
    unsafe {
        let entity_lists = get_current_entity_lists();

        let mut flat_map = BTreeMap::new();

        let serialized_entities: Vec<_> = entity_lists
            .iter()
            .filter_map(|e| e.as_ref().ok())
            .flat_map(|list| list.serialize_all().into_values().flatten())
            .collect();

        flat_map.insert("entities", json!(serialized_entities));

        let game_status_text_option = resolve_pointer_chain(&[0x730, 0x10, 0x94, 0xA4])
            .and_then(|ptr| {
                let text_ptr = ptr as *const i8;
                CStr::from_ptr(text_ptr).to_str().ok().map(|s| s.trim().to_lowercase())
            });

        let mut is_game_over = 0;
        let mut is_game_paused = 0;

        if let Some(ref text) = game_status_text_option {
            if text == "game over" {
                is_game_over = 1;
            } 
            else if text == "game paused" {
                is_game_paused = 1;
            }
        }

        GAME_OVER.store(is_game_over, Ordering::SeqCst);
        GAME_PAUSED.store(is_game_paused, Ordering::SeqCst);

        let buttons_option = EntityArray::<6>::new(&vec![0x730, 0x404]).ok();

        let mut interaction_buttons: Vec<_> = Vec::default();

        if let Some(buttons) = buttons_option {
            interaction_buttons = buttons
                .entities
                .iter()
                .filter_map(|e| e.as_ref())
                .map(|entity| entity.serialize())
                .collect();
        }

        flat_map.insert("interaction_buttons", json!(interaction_buttons));

        let money: u32 = match resolve_pointer_chain(&[0x730, 0x3F0]) {
            Some(ptr) => *(ptr as *const u32),
            None => 0,
        };

        let weapon_level: u8 = match resolve_pointer_chain(&[0x730, 0x3E4]) {
            Some(ptr) => *(ptr as *const u8),
            None => 0,
        };

        let food_data = json!({
            "count": *(0x005DF58C as *const u8),
            "quality": *(0x005E89DC as *const u8)
        });

        let button_slot_offsets = [0x314, 0x31C, 0x320, 0x328, 0x32C, 0x33C, 0x340];

        let button_slot_prices: Value = button_slot_offsets
            .iter()
            .enumerate()
            .map(|(i, offset)| {
                let value = resolve_pointer_chain(&[0x730, *offset])
                    .map(|ptr| *(ptr as *const u32))
                    .unwrap_or(0);
                ((i + 1).to_string(), json!(value))
            })
            .collect::<serde_json::Map<_, _>>()
            .into();

        flat_map.insert("game_over", json!(GAME_OVER.load(Ordering::SeqCst)));
        flat_map.insert("game_paused", json!(GAME_PAUSED.load(Ordering::SeqCst)));
        flat_map.insert("money", json!(money));
        flat_map.insert("food_data", food_data);
        flat_map.insert("weapon_level", json!(weapon_level));
        flat_map.insert("button_slot_prices", button_slot_prices);

        if flat_map.is_empty() {
            return "{}\n".to_string();
        }

        let json = serde_json::to_string(&flat_map).unwrap_or_else(|_| "{}".to_string());

        format!("{}\n", json)
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn DllMain(_: *const (), reason: u32, _: *const ()) -> i32 {
    if reason == 1 {
        unsafe {
            launch_overlay_thread();
        }
        thread::spawn(|| unsafe {
            run();
        });
    }
    1
}

unsafe fn launch_overlay_thread() {
    thread::spawn(|| {
        unsafe {
            init_overlay_state();
        }
        render_gui::init_window();
    });
}

fn get_current_entity_lists() -> [Result<EntityList, String>; 25] {
    unsafe {
        array::from_fn(|i| {
            EntityList::new(
                get_all_entity_list_pointer_chains()
                    .get(i)
                    .expect("Could not get entity list"),
            )
        })
    }
}

unsafe fn run() {
    unsafe {
        setup_console();
        start_pipe_server();
        start_pipe_server_input();

        enable_raw_mode().expect("Could not enter raw mode!");
        let mut stdout = std::io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)
            .expect("Could not Execute Enter Altername Screen and Enable Mouse Capture");

        loop {
            let entity_lists = get_current_entity_lists();
            
            update_gui_window_pos();

            OVERLAY_STATE
                .get()
                .expect("Overlay state not initialized")
                .lock()
                .unwrap()
                .clear();

            entity_lists
                .iter()
                .filter_map(|e| e.as_ref().ok())
                .for_each(|entity_list| {
                    let _ = entity_list.draw_debug_gui_all();
                });

            if let Some(hwnd) = OVERLAY_HWND {
                InvalidateRect(hwnd, std::ptr::null(), 1);
            }

            if event::poll(Duration::from_millis(10)).expect("Could not poll event!") {
                if let Event::Key(key) = event::read().expect("Could not read event!") {
                    if key.code == KeyCode::Char('q') {
                        break;
                    }
                }
            }
        }
    }
}
