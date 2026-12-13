//! Windows transport. A single worker owns all key downs and releases.
use serde::Serialize;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, SendInput,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, SetForegroundWindow,
};

// Physical US keys Y U I O P / H J K L ; / N M , . /
const SCAN: [u16; 15] = [
    0x15, 0x16, 0x17, 0x18, 0x19, 0x23, 0x24, 0x25, 0x26, 0x27, 0x31, 0x32, 0x33, 0x34, 0x35,
];

fn send(i: usize, down: bool) -> bool {
    let key = KEYBDINPUT {
        wScan: SCAN[i],
        dwFlags: KEYEVENTF_SCANCODE | if down { 0 } else { KEYEVENTF_KEYUP },
        ..Default::default()
    };
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: key },
    };
    unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) == 1 }
}
const TARGET: &str = "TgcMainWindow";

type Score = Vec<(u32, u8)>;

#[derive(Default)]
pub struct Player {
    active: Mutex<Option<Job>>,
}

struct Job {
    stop: Arc<AtomicBool>,
    join: thread::JoinHandle<()>,
}

fn end(job: Option<Job>) {
    if let Some(j) = job {
        j.stop.store(true, Ordering::Release);
        let _ = j.join.join();
    }
}

impl Player {
    pub fn stop(&self) {
        end(self.active.lock().unwrap().take());
    }
}

#[derive(Clone, Serialize)]
struct Progress {
    id: u32,
    ms: u32,
    reason: &'static str,
    sent: usize,
}

fn valid(n: &[(u32, u8)], duration: u32, speed: f64) -> bool {
    !n.is_empty()
        && n.len() <= 60000
        && duration <= 3600000
        && (0.5..=1.5).contains(&speed)
        && n.iter().all(|&(t, k)| t < duration && k < 15)
        && n.windows(2).all(|w| w[0] < w[1])
}

#[tauri::command]
pub fn silence(player: tauri::State<Player>) {
    player.stop();
}

#[tauri::command]
pub fn perform(
    app: AppHandle,
    player: tauri::State<Player>,
    id: u32,
    notes: Score,
    start: u32,
    duration: u32,
    speed: f64,
) -> Result<(), String> {
    let mut slot = player.active.lock().unwrap();
    end(slot.take());
    if !valid(&notes, duration, speed) || start >= duration {
        return Err("琴谱数据异常".into());
    }
    let class: Vec<u16> = TARGET.encode_utf16().chain([0]).collect();
    let hwnd = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    if hwnd.is_null() {
        return Err("未找到光遇窗口，请先打开游戏和乐器".into());
    }
    if unsafe { GetForegroundWindow() } != hwnd {
        unsafe {
            SetForegroundWindow(hwnd);
        }
    }
    let target = hwnd as usize;
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let join = thread::spawn(move || {
        let notify = |ms, reason, sent| {
            let _ = app.emit(
                "transport",
                Progress {
                    id,
                    ms,
                    reason,
                    sent,
                },
            );
        };
        let active = || unsafe { GetForegroundWindow() as usize == target };
        let cancelled = || cancel.load(Ordering::Acquire);
        // Wait for the game and for the shortcut modifiers to be released.
        let ready = || {
            active()
                && [0x11, 0x12, 0x10].iter().all(|vk| unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(*vk) >= 0
                })
        };
        let wait = Instant::now();
        let mut seen = false;
        while wait.elapsed() < Duration::from_secs(5) {
            if wait.elapsed() >= Duration::from_millis(400) && ready() {
                break;
            }
            if wait.elapsed() >= Duration::from_millis(600) && !seen {
                notify(start, "waiting", 0);
                seen = true;
            }
            if cancelled() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if !ready() {
            notify(start, "focus", 0);
            return;
        }
        let epoch = Instant::now();
        let mut next = notes.partition_point(|n| n.0 < start);
        let mut held = [0u64; 15];
        let mut due = 0;
        let mut sent = 0;
        let (at, why) = 'clock: loop {
            let elapsed = epoch.elapsed().as_millis() as u64;
            let pos = start + (elapsed as f64 * speed) as u32;
            if cancelled() {
                break (pos, "cancel");
            }
            if !active() {
                break (pos, "focus");
            }
            if pos >= duration {
                break (0, "end");
            }
            for (k, time) in held.iter_mut().enumerate() {
                if *time > 0 && elapsed >= *time {
                    if !send(k, false) {
                        break 'clock (pos, "blocked");
                    }
                    *time = 0;
                }
            }
            while next < notes.len() && notes[next].0 <= pos {
                let (t, k) = notes[next];
                next += 1;
                if pos - t > 110 || !active() || cancelled() {
                    continue;
                }
                let i = k as usize;
                if held[i] != 0 && !send(i, false) {
                    break 'clock (pos, "blocked");
                }
                if !send(i, true) {
                    break 'clock (pos, "blocked");
                }
                sent += 1;
                held[i] = elapsed + 100;
            }
            if elapsed >= due {
                notify(pos, "play", sent);
                due = elapsed + 80;
            }
            thread::sleep(Duration::from_millis(3));
        };
        for (i, t) in held.iter().enumerate() {
            if *t != 0 {
                send(i, false);
            }
        }
        if why != "cancel" {
            notify(at, why, sent);
        }
    });
    *slot = Some(Job { stop, join });
    Ok(())
}

#[test]
fn reject_invalid() {
    assert!(valid(&[(0, 1), (0, 2), (90, 1)], 100, 1.0));
    assert!(!valid(&[(0, 1)], 100, f64::NAN));
    assert!(!valid(&[(0, 1)], 100, 1.51));
    assert!(!valid(&[(0, 1)], 3_600_001, 1.0));
    for v in [
        vec![],
        vec![(0, 15)],
        vec![(20, 1), (2, 1)],
        vec![(1, 1), (1, 1)],
        vec![(100, 1)],
    ] {
        assert!(!valid(&v, 100, 1.0));
    }
}
