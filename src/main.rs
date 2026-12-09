#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn main() {
    i_cast_fireball::run();
}

#[cfg(any(target_arch = "wasm32", target_os = "android"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn start_game() {
    i_cast_fireball::run();
}
