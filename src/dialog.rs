use crate::{art::*, wide};
use std::{
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{Dialogs::*, EM_SETSEL},
        Shell::*,
        WindowsAndMessaging::*,
    },
};

pub fn warn(win: HWND, msg: &str) {
    unsafe {
        MessageBoxW(
            win,
            wide(msg).as_ptr(),
            wide("桌面贴图").as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
}

pub fn open(win: HWND) -> Option<String> {
    unsafe {
        let mut buf = vec![0u16; 32768];
        let filter =
            wide("图片文件\0*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.webp;*.tif;*.tiff\0所有文件\0*.*\0");
        let title = wide("选择桌面贴图");
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: win,
            lpstrFilter: filter.as_ptr(),
            lpstrFile: buf.as_mut_ptr(),
            nMaxFile: buf.len() as u32,
            lpstrTitle: title.as_ptr(),
            Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST,
            ..Default::default()
        };
        if GetOpenFileNameW(&mut dialog) == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(
            &buf[..buf.iter().position(|&v| v == 0)?],
        ))
    }
}

pub fn dropped(drop: HDROP) -> Vec<String> {
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
        let mut result = vec![];
        for i in 0..count.min(32) {
            let len = DragQueryFileW(drop, i, null_mut(), 0);
            let mut data = vec![0u16; len as usize + 1];
            if DragQueryFileW(drop, i, data.as_mut_ptr(), len + 1) > 0 {
                result.push(String::from_utf16_lossy(&data[..len as usize]));
            }
        }
        DragFinish(drop);
        result
    }
}

unsafe extern "system" fn input(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_INITDIALOG => {
            SetDlgItemInt(hwnd, 102, lp as u32, 0);
            SendDlgItemMessageW(hwnd, 102, EM_SETSEL, 0, -1);
            1
        }
        WM_COMMAND => match (wp & 0xffff) as i32 {
            IDOK => {
                let mut ok = 0;
                let n = GetDlgItemInt(hwnd, 102, &mut ok, 0);
                if ok != 0 && (16..=8192).contains(&n) {
                    EndDialog(hwnd, n as isize);
                } else {
                    warn(hwnd, "请输入 16 到 8192 之间的整数。");
                }
                1
            }
            IDCANCEL => {
                EndDialog(hwnd, 0);
                1
            }
            _ => 0,
        },
        WM_CLOSE => {
            EndDialog(hwnd, 0);
            1
        }
        _ => 0,
    }
}
pub fn width(win: HWND, current: i32) -> Option<i32> {
    unsafe {
        let n = DialogBoxParamW(
            GetModuleHandleW(null()),
            101usize as _,
            win,
            Some(input),
            current as isize,
        );
        (n > 0).then_some(n as i32)
    }
}

pub fn popup(win: HWND, image: bool) -> u32 {
    unsafe {
        let m = CreatePopupMenu();
        if m.is_null() {
            return 0;
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        for (cmd, label) in [
            (
                OPEN,
                if image {
                    "更换图片…"
                } else {
                    "选择图片…"
                },
            ),
            (NEW, "新建贴图"),
            (0, ""),
            (SIZE, "调整宽度…"),
            (RESET, "适应屏幕"),
            (0, ""),
            (REMOVE, "关闭此贴图"),
            (QUIT, "退出桌面贴图"),
        ] {
            if !image && matches!(cmd, SIZE | RESET) {
                continue;
            }
            if !image && cmd == 0 && GetMenuItemCount(m) == 3 {
                continue;
            }
            AppendMenuW(
                m,
                if cmd == 0 { MF_SEPARATOR } else { MF_STRING },
                cmd as usize,
                wide(label).as_ptr(),
            );
        }
        SetForegroundWindow(win);
        let action = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            win,
            null(),
        ) as u32;
        DestroyMenu(m);
        action
    }
}
