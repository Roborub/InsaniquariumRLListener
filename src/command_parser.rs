use std::sync::atomic::Ordering;

use crate::{global::GAME_OVER, render_gui::OVERLAY_STATE, windows_input::{click_at, set_mouse_enabled}};

pub fn parse_command(command: &str) {
    let parts: Vec<&str> = command.trim().split(":").collect();

    match parts.as_slice() {
        ["click_at", x, y] => {
            if let (Ok(x_raw), Ok(y_raw)) = (x.parse::<i32>(), y.parse::<i32>()) {
                println!("Clicking at ({}, {})", x, y);
                if let Some(mutex) = OVERLAY_STATE.get()
                {
                    match mutex.lock() {
                        Ok(mut guarded_overlay) => {
                            guarded_overlay.store_last_click(x_raw, y_raw);
                        }
                        Err(e) => { eprintln!("Error locking overlay mutex: {:?}", e); }
                    }
                }
                click_at(x_raw, y_raw);
            }else
            {
                println!("Could not click using x y values of x: {} y: {}", x, y);
            }
        },
        ["reset_game"] => {
            println!("Resetting game!");
            GAME_OVER.store(0, Ordering::SeqCst);
        },
        ["set_mouse_active", is_mouse_active] => {
            println!("Set mouse active to {is_mouse_active}");
            let is_mouse_active_bool: bool = is_mouse_active.to_lowercase().parse().unwrap();
            set_mouse_enabled(is_mouse_active_bool);
        },
        _ => println!("Unknown Command {}", command),
    }
}


