use crate::{guide, picker, transport};
use tauri::{
    AppHandle, Emitter, Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

fn show(app: &AppHandle, toggle: bool) {
    if let Some(w) = app.get_webview_window("main") {
        if toggle && w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.unminimize();
            let _ = w.show();
            if !toggle {
                let _ = w.set_focus();
            }
        }
    }
}

fn shortcuts(app: AppHandle) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};
    std::thread::spawn(move || unsafe {
        let null = std::ptr::null_mut();
        let h = RegisterHotKey(null, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'H' as u32);
        let p = RegisterHotKey(null, 2, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'P' as u32);
        let mut msg: MSG = std::mem::zeroed();
        while (h != 0 || p != 0) && GetMessageW(&mut msg, null, WM_HOTKEY, WM_HOTKEY) > 0 {
            if picker::OPEN.load(std::sync::atomic::Ordering::Acquire) {
                continue;
            }
            if msg.wParam == 1 {
                show(&app, true)
            } else {
                let _ = app.emit_to("main", "toggle-play", ());
            }
        }
    });
}

pub fn run() {
    let app = tauri::Builder::default()
        .manage(transport::Player::default())
        .setup(|app| {
            let restore = MenuItem::with_id(app, "restore", "显示主窗口", true, None::<&str>)?;
            let stop = MenuItem::with_id(app, "stop", "停止播放", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&restore, &stop, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("LightMeetsPiano  |  Ctrl+Alt+H")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "restore" => show(app, false),
                    "stop" => {
                        app.state::<transport::Player>().stop();
                        let _ = app.emit_to("main", "halt", ());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|t, e| {
                    if matches!(
                        e,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show(t.app_handle(), false)
                    }
                })
                .build(app)?;
            shortcuts(app.handle().clone());
            Ok(())
        })
        .invoke_handler(guide::guard_perform(tauri::generate_handler![
            transport::perform,
            transport::silence,
            picker::select_score,
            guide::guide_open,
            guide::guide_focus,
            guide::guide_detect,
            guide::guide_close
        ]))
        .build(tauri::generate_context!())
        .expect("启动失败");
    app.run(|app, event| match event {
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::Destroyed,
            ..
        } if label == "main" => {
            guide::shutdown(app);
            app.state::<transport::Player>().stop();
        }
        tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit => {
            guide::shutdown(app);
            app.state::<transport::Player>().stop();
        }
        _ => {}
    });
}
