use std::sync::atomic::AtomicU8;

pub static GAME_OVER:AtomicU8 = AtomicU8::new(0);
pub static GAME_PAUSED:AtomicU8 = AtomicU8::new(0);
