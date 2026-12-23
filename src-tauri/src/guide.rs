//! Windows practice overlay. It never injects input or opens the game process.
use crate::transport::Player;
use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tauri::{
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
    ipc::Invoke,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, ClientToScreen, CreateCompatibleDC,
        CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC,
        SRCCOPY, SelectObject,
    },
    UI::WindowsAndMessaging::{
        FindWindowW, GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetForegroundWindow, GetWindowLongW,
        GetWindowRect, HWND_TOPMOST, IsIconic, IsWindow, IsWindowVisible, SW_HIDE, SW_RESTORE,
        SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        SWP_SHOWWINDOW, SetForegroundWindow, SetWindowLongW, SetWindowPos, ShowWindowAsync,
        WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_STATICEDGE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_EX_WINDOWEDGE,
        WS_OVERLAPPEDWINDOW, WS_POPUP,
    },
};

const CLOSED: &str = "跟练窗口已关闭";

// Each open gets a separate identity. A late destroy event from an old webview
// must never tear down the next session or re-enable automatic playback.
struct Session {
    game: usize,
    main: usize,
}
static ACTIVE: Mutex<Option<Arc<Session>>> = Mutex::new(None);
static CAPTURE: Mutex<()> = Mutex::new(());

impl Session {
    fn current(self: &Arc<Self>) -> bool {
        ACTIVE
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, self))
    }

    fn release(self: &Arc<Self>) -> bool {
        let mut active = ACTIVE.lock().unwrap();
        active.take_if(|s| Arc::ptr_eq(s, self)).is_some()
    }

    // Only hand focus back from one of our own windows following an explicit
    // user action. The tracking loop never activates or restores anything.
    fn focus_game(&self, guide: usize) {
        let game = self.game as HWND;
        unsafe {
            let foreground = GetForegroundWindow() as usize;
            if (foreground == self.main || foreground == guide) && game_window() == game {
                if IsIconic(game) != 0 {
                    ShowWindowAsync(game, SW_RESTORE);
                }
                SetForegroundWindow(game);
            }
        }
    }

    fn raise_controls(&self, guide: usize) {
        let main = self.main as HWND;
        unsafe {
            if [self.game, self.main, guide].contains(&(GetForegroundWindow() as usize))
                && GetWindowLongW(main, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
            {
                SetWindowPos(
                    main,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | SWP_NOMOVE | SWP_NOSIZE,
                );
            }
        }
    }
}

// Serialize the synchronous perform command with the reservation in guide_open.
// Once reserved, no shortcut or IPC request can restart the keyboard worker.
pub fn guard_perform(
    dispatch: impl Fn(Invoke<tauri::Wry>) -> bool,
) -> impl Fn(Invoke<tauri::Wry>) -> bool {
    move |request| {
        if request.message.command() != "perform" {
            return dispatch(request);
        }
        let active = ACTIVE.lock().unwrap();
        if active.is_some() || request.message.webview_ref().label() != "main" {
            request.resolver.reject("请先退出跟练");
            return true;
        }
        dispatch(request)
    }
}

fn game_window() -> HWND {
    unsafe { FindWindowW(windows_sys::core::w!("TgcMainWindow"), std::ptr::null()) }
}

fn handle(window: &WebviewWindow) -> Result<usize, String> {
    window
        .hwnd()
        .map(|h| h.0 as usize)
        .map_err(|e| e.to_string())
}

// Tao opts into per-monitor DPI awareness. Keep client size and origin in
// physical pixels; percentages returned to the webview need no DPI multiplier.
#[derive(PartialEq, Eq, Clone, Copy)]
struct Client {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
fn client_area(game: HWND) -> Option<Client> {
    let mut origin = POINT::default();
    let mut client = RECT::default();
    unsafe {
        if game.is_null()
            || IsIconic(game) != 0
            || IsWindowVisible(game) == 0
            || GetClientRect(game, &mut client) == 0
            || client.right <= 0
            || client.bottom <= 0
            || ClientToScreen(game, &mut origin) == 0
        {
            return None;
        }
    }
    Some(Client {
        x: origin.x,
        y: origin.y,
        w: client.right,
        h: client.bottom,
    })
}

// Tao can retain WS_CAPTION on undecorated top-level windows. Win32 may then
// paint a classic frame when the overlay becomes layered. Apply the popup and
// click-through styles together, before the first show. Never style the game.
const NO_EDGE: u32 =
    WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE | WS_EX_DLGMODALFRAME | WS_EX_APPWINDOW;
const PASS_THROUGH: u32 = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT;

fn overlay_styles(style: u32, extended: u32) -> (u32, u32) {
    (
        (style & !WS_OVERLAPPEDWINDOW) | WS_POPUP,
        (extended & !NO_EDGE) | PASS_THROUGH,
    )
}

fn make_overlay(guide: HWND) -> bool {
    unsafe {
        let style = GetWindowLongW(guide, GWL_STYLE) as u32;
        let ex = GetWindowLongW(guide, GWL_EXSTYLE) as u32;
        let (window, extended) = overlay_styles(style, ex);
        if style == window && ex == extended {
            return true;
        }
        SetWindowLongW(guide, GWL_STYLE, window as i32);
        SetWindowLongW(guide, GWL_EXSTYLE, extended as i32);
        if SetWindowPos(
            guide,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        ) == 0
        {
            return false;
        }
        let style = GetWindowLongW(guide, GWL_STYLE) as u32;
        let ex = GetWindowLongW(guide, GWL_EXSTYLE) as u32;
        (style, ex) == overlay_styles(style, ex)
    }
}

// Check the actual overlay bounds on later ticks to absorb WM_DPICHANGED.
fn align(game: HWND, guide: HWND) -> bool {
    let Some(client) = client_area(game) else {
        return false;
    };
    let mut bounds = RECT::default();
    unsafe {
        if !make_overlay(guide) || GetWindowRect(guide, &mut bounds) == 0 {
            return false;
        }
        if bounds.left == client.x
            && bounds.top == client.y
            && bounds.right - bounds.left == client.w
            && bounds.bottom - bounds.top == client.h
        {
            return true;
        }
        SetWindowPos(
            guide,
            std::ptr::null_mut(),
            client.x,
            client.y,
            client.w,
            client.h,
            SWP_NOACTIVATE | SWP_NOZORDER,
        ) != 0
    }
}

fn follow(session: Arc<Session>, overlay: WebviewWindow, guide: usize) {
    let game = session.game as HWND;
    let mut visible = false;
    while session.current() {
        if unsafe { IsWindow(game) == 0 || IsWindow(session.main as HWND) == 0 } {
            let _ = overlay.destroy();
            break;
        }
        let foreground = unsafe { GetForegroundWindow() } as usize;
        let allowed = [session.game, session.main, guide].contains(&foreground);
        let show = allowed && align(game, guide as HWND);
        if !session.current() {
            break;
        }
        // Tao's normal show() may activate the window. Reveal only after alignment.
        if show && (!visible || unsafe { IsWindowVisible(guide as HWND) == 0 }) {
            let shown = unsafe {
                SetWindowPos(
                    guide as HWND,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE,
                )
            };
            if shown == 0 {
                let _ = overlay.destroy();
                break;
            }
            session.raise_controls(guide);
            let _ = overlay.emit_to("main", "guide-visible", ());
        } else if !show && visible {
            unsafe {
                ShowWindowAsync(guide as HWND, SW_HIDE);
            }
            let _ = overlay.emit_to("main", "guide-blur", ());
        }
        visible = show;
        thread::sleep(Duration::from_millis(40));
    }
}

fn open(app: &AppHandle, session: &Arc<Session>) -> Result<(), String> {
    let mut builder =
        WebviewWindowBuilder::new(app, "guide", WebviewUrl::App("index.html?guide".into()));
    // Seed the hidden webview with the actual game aspect ratio instead of
    // letting the first JS layout use the builder's default 800 x 600 size.
    if let Some(c) = client_area(session.game as HWND) {
        let scale = app
            .monitor_from_point((c.x + c.w / 2) as f64, (c.y + c.h / 2) as f64)
            .ok()
            .flatten()
            .map_or(1., |m| m.scale_factor());
        builder = builder
            .position(c.x as f64 / scale, c.y as f64 / scale)
            .inner_size(c.w as f64 / scale, c.h as f64 / scale);
    }
    let overlay = builder
        .title("LightMeetsPiano · 跟练")
        .visible(false)
        .focused(false)
        .focusable(false)
        .skip_taskbar(true)
        .transparent(true)
        .shadow(false)
        .decorations(false)
        .always_on_top(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .disable_drag_drop_handler()
        .build()
        .map_err(|e| format!("跟练窗口创建失败：{e}"))?;
    let owner = app.clone();
    let token = session.clone();
    overlay.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) && token.release() {
            let _ = owner.emit_to("main", "guide-closed", ());
        }
    });
    if !session.current() {
        let _ = overlay.destroy();
        return Err(CLOSED.into());
    }
    let guide = handle(&overlay)?;
    if !make_overlay(guide as HWND) {
        return Err("无法创建透明提示层".into());
    }
    align(session.game as HWND, guide as HWND);
    session.focus_game(guide);
    let monitor = session.clone();
    thread::Builder::new()
        .name("guide-follow".into())
        .spawn(move || follow(monitor, overlay, guide))
        .map_err(|_| "无法跟随游戏窗口")?;
    Ok(())
}

#[tauri::command]
pub async fn guide_open(app: AppHandle) -> Result<bool, String> {
    let game = game_window() as usize;
    if game == 0 {
        return Ok(false);
    }
    let main = app.get_webview_window("main").ok_or("播放器已关闭")?;
    let session = Arc::new(Session {
        game,
        main: handle(&main)?,
    });
    {
        let mut active = ACTIVE.lock().unwrap();
        if active.is_some() {
            return Err("已打开跟练".into());
        }
        *active = Some(session.clone());
    }
    app.state::<Player>().stop();
    if let Err(error) = open(&app, &session) {
        if session.release() {
            if let Some(view) = app.get_webview_window("guide") {
                let _ = view.destroy();
            }
        }
        return Err(error);
    }
    Ok(true)
}

#[tauri::command]
pub fn guide_focus(app: AppHandle) -> Result<(), String> {
    let session = ACTIVE.lock().unwrap().clone().ok_or(CLOSED)?;
    let overlay = app.get_webview_window("guide").ok_or(CLOSED)?;
    let guide = handle(&overlay)?;
    session.focus_game(guide);
    session.raise_controls(guide);
    Ok(())
}

const NOT_VISIBLE: &str = "等待返回光遇";
const NO_FRAME: &str = "等待游戏画面";

fn visible_game(session: &Arc<Session>, guide: usize) -> Result<Client, &'static str> {
    let game = session.game as HWND;
    if !session.current() || game.is_null() || game_window() != game {
        return Err(CLOSED);
    }
    let foreground = unsafe { GetForegroundWindow() } as usize;
    if ![session.game, session.main, guide].contains(&foreground) {
        return Err(NOT_VISIBLE);
    }
    client_area(game).ok_or(NOT_VISIBLE)
}

fn frame_bytes(w: i32, h: i32) -> Option<usize> {
    if w < 1 || h < 1 || i64::from(w) * i64::from(h) > 8192 * 4320 {
        return None;
    }
    Some(w as usize * h as usize * 4)
}

// GPU-rendered Sky windows can return a successful all-black GetDC(game).
// Read the composited client rectangle at physical screen coordinates instead.
// Never request CAPTUREBLT, store a frame, or send pixels to either webview.
fn detect_once(session: &Arc<Session>, guide: usize) -> Result<Option<[f64; 6]>, &'static str> {
    let _capture = CAPTURE.try_lock().map_err(|_| "正在识别琴键")?;
    let area = visible_game(session, guide)?;
    let Client { x, y, w, h } = area;
    let bytes = frame_bytes(w, h).ok_or(NO_FRAME)?;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    let screen = std::ptr::null_mut();
    // A 32-bit top-down DIB has exactly w*4 bytes per row. Releasing the
    // selected bitmap before reading also prevents accidental native writes.
    let mut bits = std::ptr::null_mut();
    let bitmap = unsafe {
        let source = GetDC(screen);
        if source.is_null() {
            return Err(NO_FRAME);
        }
        let memory = CreateCompatibleDC(source);
        if memory.is_null() {
            ReleaseDC(screen, source);
            return Err(NO_FRAME);
        }
        let bitmap = CreateDIBSection(
            source,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        let copied = if bitmap.is_null() || bits.is_null() {
            false
        } else {
            std::ptr::write_bytes(bits.cast::<u8>(), 0, bytes);
            let old = SelectObject(memory, bitmap);
            if old.is_null() {
                false
            } else {
                let ok = visible_game(session, guide) == Ok(area)
                    && BitBlt(memory, 0, 0, w, h, source, x, y, SRCCOPY) != 0;
                let flushed = GdiFlush() != 0;
                SelectObject(memory, old);
                ok && flushed
            }
        };
        DeleteDC(memory);
        ReleaseDC(screen, source);
        if !copied {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            return Err(NO_FRAME);
        }
        bitmap
    };
    let result = {
        // The DIB remains owned by this thread until the detector returns.
        let pixels = unsafe { std::slice::from_raw_parts(bits.cast::<u8>(), bytes) };
        if pixels
            .chunks_exact(4)
            .step_by(97)
            .all(|p| p[0] < 5 && p[1] < 5 && p[2] < 5)
        {
            Err(NO_FRAME)
        } else {
            Ok(crate::detect::detect(w as usize, h as usize, pixels))
        }
    };
    unsafe {
        DeleteObject(bitmap);
    }
    // Never apply an old layout after a resize, monitor move or task switch.
    if visible_game(session, guide)? != area {
        return Ok(None);
    }
    result
}

#[tauri::command]
pub async fn guide_detect(window: WebviewWindow) -> Result<Option<[f64; 6]>, String> {
    let session = ACTIVE.lock().unwrap().clone().ok_or(CLOSED)?;
    if window.label() != "main" || handle(&window)? != session.main {
        return Err(CLOSED.into());
    }
    let overlay = window.get_webview_window("guide").ok_or(CLOSED)?;
    let guide = handle(&overlay)?;
    tauri::async_runtime::spawn_blocking(move || detect_once(&session, guide))
        .await
        .map_err(|_| NO_FRAME)?
        .map_err(String::from)
}

pub fn shutdown(app: &AppHandle) {
    let old = ACTIVE.lock().unwrap().take();
    if old.is_some() {
        if let Some(view) = app.get_webview_window("guide") {
            let _ = view.destroy();
        }
    }
}

#[tauri::command]
pub fn guide_close(app: AppHandle) {
    shutdown(&app);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guide_has_no_title_bar_and_is_always_click_through() {
        let (style, ex) = overlay_styles(0x14cb0000, 0x40118);
        assert_eq!(style & WS_OVERLAPPEDWINDOW, 0);
        assert_ne!(style & WS_POPUP, 0);
        assert_eq!(ex & NO_EDGE, 0);
        assert_eq!(ex & PASS_THROUGH, PASS_THROUGH);
        assert_ne!(ex & WS_EX_TOPMOST, 0);
        assert_eq!(overlay_styles(style, ex), (style, ex));
    }
    #[test]
    fn allocation_is_bounded_and_uses_exact_bgra_stride() {
        assert_eq!(frame_bytes(1387, 831), Some(1387 * 831 * 4));
        assert_eq!(frame_bytes(8192, 4320), Some(8192 * 4320 * 4));
        assert_eq!(frame_bytes(0, 300), None);
        assert_eq!(frame_bytes(-1, 300), None);
        assert_eq!(frame_bytes(i32::MAX, i32::MAX), None);
    }

    #[test]
    #[ignore = "requires Sky in front with the 15-key instrument open"]
    fn live_instrument() {
        let game = game_window();
        assert!(!game.is_null() && game == unsafe { GetForegroundWindow() });
        let session = Arc::new(Session {
            game: game as usize,
            main: 0,
        });
        *ACTIVE.lock().unwrap() = Some(session.clone());
        for _ in 0..3 {
            let c = client_area(game).unwrap();
            let start = std::time::Instant::now();
            let [l, t, r, b, w, h] = detect_once(&session, 0).unwrap().unwrap();
            assert!(l < r && t < b && w > 0. && h > 0.);
            let (x, y) = (c.w as f64, c.h as f64);
            println!(
                "{}x{} Y ({:.1}, {:.1}) / ({:.1}, {:.1}) in {:?}",
                c.w,
                c.h,
                l * x,
                t * y,
                r * x,
                b * y,
                start.elapsed()
            );
        }
        session.release();
    }
}
