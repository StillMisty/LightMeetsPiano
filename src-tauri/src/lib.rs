#[cfg(windows)]
mod detect;
#[cfg(windows)]
mod guide;
#[cfg(windows)]
mod picker;
#[cfg(windows)]
mod player;
#[cfg(windows)]
#[path = "music/windows.rs"]
mod transport;
#[cfg(windows)]
pub use player::run;

#[cfg(not(windows))]
pub mod music;

#[cfg(not(windows))]
#[tauri::command]
async fn press_key(key: String) {
    music::press_key(&key).await;
}

#[cfg(not(windows))]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![press_key])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
