use std::{
    ffi::OsString,
    fs::File,
    io::Read,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::{
    System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    },
    UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER,
        OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    },
};
pub static OPEN: AtomicBool = AtomicBool::new(false);
const LIMIT: u64 = 8 * 1024 * 1024;

fn load_selected(path: PathBuf) -> Result<Vec<u8>, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !ext.eq_ignore_ascii_case("txt") && !ext.eq_ignore_ascii_case("json") {
        return Err("请选择 TXT 或 JSON 琴谱".into());
    }
    let f = File::open(&path).map_err(|_| "无法打开琴谱，请检查文件权限")?;
    if !f.metadata().is_ok_and(|m| m.is_file()) {
        return Err("请选择普通琴谱文件".into());
    }
    let mut buf = Vec::new();
    f.take(LIMIT + 1)
        .read_to_end(&mut buf)
        .map_err(|_| "读取失败，请重新选择琴谱")?;
    if buf.is_empty() {
        return Err("这份琴谱为空".into());
    }
    if buf.len() as u64 > LIMIT {
        return Err("请选择 8 MB 以内的琴谱".into());
    }
    Ok(buf)
}

// Windows owns the modal dialog. No path is accepted from the webview.
fn choose(owner: usize) -> Result<Vec<u8>, String> {
    let filter: Vec<u16> =
        "光遇琴谱 (*.txt, *.json)\0*.txt;*.json\0TXT 琴谱 (*.txt)\0*.txt\0JSON 琴谱 (*.json)\0*.json\0\0".encode_utf16().collect();
    let title: Vec<u16> = "选择琴谱 · LightMeetsPiano\0".encode_utf16().collect();
    let mut path = vec![0u16; 32768];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        nFilterIndex: 1,
        lpstrFilter: filter.as_ptr(),
        lpstrTitle: title.as_ptr(),
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        Flags: OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_HIDEREADONLY
            | OFN_DONTADDTORECENT,
        ..Default::default()
    };
    // All pointers above live across the synchronous dialog call on this STA.
    unsafe {
        if CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        ) < 0
        {
            return Err("无法启动系统文件选择器".into());
        }
        let selected = GetOpenFileNameW(&mut ofn) != 0;
        let error = if selected { 0 } else { CommDlgExtendedError() };
        CoUninitialize();
        if !selected {
            return if error == 0 {
                Ok(Vec::new())
            } else {
                Err(format!("无法打开选谱窗口 ({error:#x})"))
            };
        }
    }
    let len = path.iter().position(|n| *n == 0).ok_or("文件路径过长")?;
    load_selected(PathBuf::from(OsString::from_wide(&path[..len])))
}

struct Reset;
impl Drop for Reset {
    fn drop(&mut self) {
        OPEN.store(false, Ordering::Release)
    }
}
#[tauri::command]
pub async fn select_score(window: tauri::Window) -> Result<tauri::ipc::Response, String> {
    let owner = window.hwnd().map_err(|_| "无法定位播放器")?.0 as usize;
    if OPEN.swap(true, Ordering::AcqRel) {
        return Err("选谱窗口已打开".into());
    }
    let _reset = Reset;
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    std::thread::Builder::new()
        .name("score-picker".into())
        .spawn(move || {
            let _ = tx.blocking_send(choose(owner));
        })
        .map_err(|_| "无法启动选谱窗口")?;
    let bytes = rx.recv().await.ok_or("选谱窗口意外关闭")??;
    Ok(tauri::ipc::Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_selected_file_without_opening_a_dialog() {
        let dir = std::env::temp_dir().join(format!("lmp-picker-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("琴谱 1.TxT");
        let file = File::create_new(&path).unwrap();
        assert!(load_selected(path.clone()).is_err());
        file.set_len(LIMIT + 1).unwrap();
        assert!(load_selected(path.clone()).is_err());
        drop(file);
        std::fs::write(&path, b"[]").unwrap();
        assert_eq!(load_selected(path.clone()).unwrap(), b"[]");
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
