#![windows_subsystem = "windows"]

mod art;
mod bitmap;
mod config;
mod dialog;

use art::*;
use bitmap::{GraphicsSession, Surface};
use config::Sticker;
use dialog::warn;
use std::{
    cell::RefCell,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::DragAcceptFiles,
        WindowsAndMessaging::*,
    },
};

const CLASS: &str = "DesktopSticker.Rust.2";
const REFRESH: u32 = WM_APP + 1;
const RAISE: u32 = WM_APP + 2;
const PICKED: u32 = WM_APP + 3;
const ZOOM_TIMER: usize = 1;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn work(x: i32, y: i32) -> RECT {
    unsafe {
        let display = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(display, &mut mi) != 0 {
            mi.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: GetSystemMetrics(SM_CXSCREEN),
                bottom: GetSystemMetrics(SM_CYSCREEN),
            }
        }
    }
}
fn scale(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd).max(96) as f32 / 96. }
}
// 从窗口消息坐标换算到屏幕坐标，拖动时使用事件原有的位置，避免延迟抖动。
fn screen_point(hwnd: HWND, x: i32, y: i32) -> POINT {
    unsafe {
        let mut p = POINT { x, y };
        ClientToScreen(hwnd, &mut p);
        p
    }
}

struct Drag {
    at: POINT,
    origin: POINT,
    button: u32,
    moved: bool,
}
struct Window {
    win: HWND,
    conf: Sticker,
    photo: Option<Surface>,
    scale: f32,
    hover: bool,
    hot: u32,
    drag: Option<Drag>,
    target: i32,
    wheel: i32,
    picker: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
}

impl Window {
    fn hit(&self, x: i32, y: i32) -> u32 {
        if let Some(s) = &self.photo {
            toolbar_hit(s.w, s.h, self.scale, x, y)
        } else {
            let id = card_hit(x as f32 / self.scale, y as f32 / self.scale);
            if id == QUIT {
                REMOVE
            } else {
                id
            }
        }
    }
    fn bounds(&self) -> (i32, i32) {
        if let Some(s) = &self.photo {
            (s.w, s.h)
        } else {
            (
                (CARD.0 as f32 * self.scale).round() as i32,
                (CARD.1 as f32 * self.scale).round() as i32,
            )
        }
    }

    fn fit(&mut self) {
        let c = &mut self.conf;
        let r = work(c.x, c.y);
        // 副屏可位于主屏左侧；拖动后至少留出一小块可操作的区域。
        c.x = c.x.clamp(r.left, (r.right - 40).max(r.left));
        c.y = c.y.clamp(r.top, (r.bottom - 40).max(r.top));
    }

    fn load(&mut self, path: &str, width: i32) -> bool {
        let r = work(self.conf.x, self.conf.y);
        let mut max = ((r.right - r.left) * 2 / 3, (r.bottom - r.top) * 2 / 3);
        // 首次贴入默认使用中等尺寸，避免高分辨率屏幕上一张图片占去大量内存。
        if width == 0 {
            max.0 = max.0.min((480. * self.scale) as i32);
            max.1 = max.1.min((400. * self.scale) as i32);
        }
        let Some(surface) = bitmap::photo(path, width, max) else {
            return false;
        };
        self.conf.path = path.into();
        self.conf.width = surface.w;
        self.conf.height = surface.h;
        self.photo = Some(surface);
        self.target = 0;
        self.hot = 0;
        self.hover = false;
        true
    }

    fn paint(&mut self) -> bool {
        let (x, y) = (self.conf.x, self.conf.y);
        let Some(s) = self.photo.as_mut() else {
            let hot = if self.hot == REMOVE { QUIT } else { self.hot };
            return card(self.scale, !self.conf.path.is_empty(), hot)
                .is_some_and(|c| c.show(self.win, x, y));
        };
        if !self.hover || bar_width(s.w, s.h, self.scale) == 0 {
            return s.show(self.win, x, y);
        }
        // 只备份右上角的工具栏区域，推送到窗口后立即还原，避免复制整幅大图。
        let stride = s.w as usize * 4;
        let n = ((142. * self.scale).ceil() as usize * 4).min(stride);
        let rows = ((42. * self.scale).ceil() as usize).min(s.h as usize);
        let mut patch = Vec::with_capacity(n * rows);
        for row in s.bytes().chunks_exact(stride).take(rows) {
            patch.extend_from_slice(&row[stride - n..]);
        }
        toolbar(s, self.scale, self.hot);
        let ok = s.show(self.win, x, y);
        for (row, orig) in s
            .bytes()
            .chunks_exact_mut(stride)
            .zip(patch.chunks_exact(n))
        {
            row[stride - n..].copy_from_slice(orig);
        }
        ok
    }

    fn zoom(&mut self, delta: i32) {
        unsafe {
            if self.photo.is_none() {
                return;
            }
            self.wheel += delta;
            let steps = self.wheel / 120;
            self.wheel %= 120;
            if steps == 0 {
                return;
            }
            let start = if self.target > 0 {
                self.target
            } else {
                self.conf.width
            };
            self.target = ((start as f64 * 1.10f64.powi(steps)).round() as i32).clamp(16, 8192);
            // 将一串滚轮输入合并为一次高质量缩放，静止时没有定时器。
            SetTimer(self.win, ZOOM_TIMER, 85, None);
        }
    }
}

thread_local! {
    // 所有窗口由同一条消息线程管理，不向 Win32 传递 Rust 对象指针。
    static WINDOWS:RefCell<Vec<Window>>=const{RefCell::new(Vec::new())};
}
fn edit<T>(hwnd: HWND, f: impl FnOnce(&mut Window) -> T) -> Option<T> {
    WINDOWS.with(|list| {
        list.try_borrow_mut()
            .ok()?
            .iter_mut()
            .find(|w| w.win == hwnd)
            .map(f)
    })
}
fn save() {
    let snapshot = WINDOWS.with(|list| list.borrow().iter().map(|x| x.conf.json()).collect());
    if let Err(e) = config::save_to(&config::file(), snapshot) {
        warn(null_mut(), &format!("无法保存贴图位置与大小。\n{e}"));
    }
}
fn make(mut conf: Sticker) -> bool {
    unsafe {
        let win = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_ACCEPTFILES,
            wide(CLASS).as_ptr(),
            wide("桌面贴图").as_ptr(),
            WS_POPUP,
            conf.x,
            conf.y,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if win.is_null() {
            return false;
        }
        let path = conf.path.clone();
        let width = conf.width;
        let s = scale(win);
        let r = work(conf.x, conf.y);
        if path.is_empty() {
            conf.x = conf
                .x
                .clamp(r.left, (r.right - (CARD.0 as f32 * s) as i32).max(r.left));
            conf.y = conf
                .y
                .clamp(r.top, (r.bottom - (CARD.1 as f32 * s) as i32).max(r.top));
        }
        let mut item = Window {
            win,
            conf,
            photo: None,
            scale: s,
            hover: false,
            hot: 0,
            drag: None,
            target: 0,
            wheel: 0,
            picker: None,
        };
        if !path.is_empty() {
            item.load(&path, width);
        }
        item.fit();
        if !item.paint() {
            DestroyWindow(win);
            return false;
        }
        WINDOWS.with(|list| list.borrow_mut().push(item));
        DragAcceptFiles(win, 1);
        ShowWindow(win, SW_SHOWNOACTIVATE);
        true
    }
}

fn add(win: HWND, path: Option<String>, offset: i32) {
    let (x, y) = edit(win, |w| {
        let (width, _) = w.bounds();
        let r = work(w.conf.x, w.conf.y);
        let room = w.conf.x + width + (CARD.0 as f32 * w.scale) as i32 + 8 <= r.right;
        let dx = if room { width + 8 } else { 36 };
        (
            w.conf.x + dx + offset,
            w.conf.y + offset + if room { 0 } else { 36 },
        )
    })
    .unwrap_or((200, 200));
    let mut cfg = Sticker::empty(x, y);
    cfg.path = path.unwrap_or_default();
    if make(cfg) {
        save()
    } else {
        warn(win, "无法新建贴图窗口。")
    }
}

fn replace(win: HWND, path: &str, width: i32) {
    let changed = edit(win, |w| {
        if !w.load(path, width) {
            return false;
        }
        let r = work(w.conf.x, w.conf.y);
        // 靠近屏幕边缘放大时，优先保证右上角操作区可见。
        w.conf.x = w.conf.x.min((r.right - w.conf.width).max(r.left));
        w.conf.y = w.conf.y.min((r.bottom - w.conf.height).max(r.top));
        w.fit();
        w.paint()
    });
    if changed == Some(true) {
        save()
    } else if changed == Some(false) {
        warn(
            win,
            "无法打开图片。请确认文件可读、格式正确，且像素总数不超过 4800 万。",
        );
    }
}

// 文件选择器加载的资源管理器扩展较重。把对话框放在短生命周期的同一程序副本中，
// 仅通过匿名管道接收 UTF-8 文件名，不写临时图片或共享路径文件。
fn choose(win: HWND) {
    if edit(win, |w| w.picker.is_some()) != Some(false) {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let owner = win as usize;
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(_) => {
            warn(win, "无法确定程序路径。");
            return;
        }
    };
    edit(win, |w| w.picker = Some(rx));
    let thread = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let value = match std::process::Command::new(exe)
                .arg("--pick")
                .arg(owner.to_string())
                .output()
            {
                Ok(out) if out.status.success() => {
                    String::from_utf8(out.stdout).map_err(|_| "无法读取图片路径。".to_string())
                }
                _ => Err("无法打开选图窗口，请直接拖入图片。".to_string()),
            };
            if tx.send(value).is_ok() {
                unsafe {
                    PostMessageW(owner as HWND, PICKED, 0, 0);
                }
            }
        });
    if thread.is_err() {
        edit(win, |w| w.picker = None);
        warn(win, "无法启动选图窗口。");
    }
}

fn command(win: HWND, action: u32) {
    unsafe {
        match action {
            OPEN => {
                choose(win);
            }
            MENU => {
                let photo = edit(win, |w| w.photo.is_some()).unwrap_or(false);
                let choice = dialog::popup(win, photo);
                if choice != 0 {
                    command(win, choice)
                }
            }
            NEW => add(win, None, 0),
            SIZE | RESET => {
                if let Some((path, width)) = edit(win, |w| (w.conf.path.clone(), w.conf.width)) {
                    let number = if action == SIZE {
                        dialog::width(win, width)
                    } else {
                        Some(-1)
                    };
                    if let Some(n) = number {
                        replace(win, &path, n);
                    }
                }
            }
            REMOVE => {
                let last = WINDOWS.with(|list| {
                    let mut list = list.borrow_mut();
                    if list.len() == 1 {
                        return true;
                    }
                    list.retain(|w| w.win != win);
                    false
                });
                // 最后一张关闭时保留配置，重新打开程序仍可恢复。
                if last {
                    command(win, QUIT)
                } else {
                    DestroyWindow(win);
                    save();
                }
            }
            QUIT => {
                save();
                PostQuitMessage(0);
            }
            PLUS | MINUS => {
                edit(win, |w| w.zoom(if action == PLUS { 120 } else { -120 }));
            }
            _ => (),
        }
    }
}

fn hover(hwnd: HWND, x: i32, y: i32) {
    unsafe {
        let button = edit(hwnd, |w| {
            let action = w.hit(x, y);
            if !w.hover {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut t);
            }
            let changed = (!w.hover && w.photo.is_some()) || action != w.hot;
            w.hot = action;
            w.hover = true;
            if changed {
                w.paint();
            }
            action
        })
        .unwrap_or(0);
        SetCursor(LoadCursorW(
            null_mut(),
            if button == 0 { IDC_SIZEALL } else { IDC_HAND },
        ));
    }
}

unsafe extern "system" fn wnd(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let x = lp as i16 as i32;
    let y = (lp >> 16) as i16 as i32;
    match msg {
        WM_MOUSEMOVE => {
            let p = screen_point(hwnd, x, y);
            let pos = edit(hwnd, |w| {
                let d = w.drag.as_mut()?;
                let dx = p.x - d.at.x;
                let dy = p.y - d.at.y;
                if !d.moved && dx.abs() + dy.abs() < (4. * w.scale) as i32 {
                    return None;
                }
                d.moved = true;
                w.conf.x = d.origin.x + dx;
                w.conf.y = d.origin.y + dy;
                Some((w.conf.x, w.conf.y))
            })
            .flatten();
            if let Some((xx, yy)) = pos {
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    xx,
                    yy,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            } else {
                hover(hwnd, x, y)
            }
        }
        WM_MOUSELEAVE => {
            edit(hwnd, |w| {
                let changed = w.hover && (w.photo.is_some() || w.hot != 0);
                w.hover = false;
                w.hot = 0;
                if changed {
                    w.paint();
                }
            });
        }
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            edit(hwnd, |w| {
                w.drag = Some(Drag {
                    at: screen_point(hwnd, x, y),
                    origin: POINT {
                        x: w.conf.x,
                        y: w.conf.y,
                    },
                    button: w.hit(x, y),
                    moved: false,
                })
            });
        }
        WM_LBUTTONUP => {
            let drag = edit(hwnd, |w| w.drag.take()).flatten();
            ReleaseCapture();
            if let Some(d) = drag {
                if d.moved {
                    edit(hwnd, |w| {
                        w.fit();
                        w.paint();
                    });
                    save();
                } else if d.button != 0 && edit(hwnd, |w| w.hit(x, y)) == Some(d.button) {
                    command(hwnd, d.button);
                }
            }
        }
        WM_CAPTURECHANGED => {
            edit(hwnd, |w| w.drag = None);
        }
        WM_RBUTTONUP => command(hwnd, MENU),
        WM_MOUSEWHEEL => {
            edit(hwnd, |w| w.zoom((wp >> 16) as i16 as i32));
        }
        WM_TIMER if wp == ZOOM_TIMER => {
            KillTimer(hwnd, ZOOM_TIMER);
            if let Some((path, width)) = edit(hwnd, |w| {
                (w.conf.path.clone(), std::mem::take(&mut w.target))
            }) {
                if width > 0 {
                    replace(hwnd, &path, width);
                }
            }
        }
        PICKED => {
            let result = edit(hwnd, |w| {
                let value = w.picker.as_ref()?.try_recv().ok()?;
                w.picker = None;
                Some(value)
            })
            .flatten();
            match result {
                Some(Ok(path)) if !path.is_empty() => replace(hwnd, &path, 0),
                Some(Err(msg)) => warn(hwnd, &msg),
                _ => (),
            }
        }
        WM_DROPFILES => {
            let mut paths = dialog::dropped(wp as _).into_iter();
            if let Some(path) = paths.next() {
                replace(hwnd, &path, 0);
            }
            for (index, path) in paths.enumerate() {
                add(hwnd, Some(path), index as i32 * 28);
            }
        }
        WM_COMMAND => command(hwnd, (wp & 0xffff) as u32),
        WM_CLOSE => command(hwnd, REMOVE),
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            PostMessageW(hwnd, REFRESH, 0, 0);
        }
        REFRESH => {
            edit(hwnd, |w| {
                w.scale = scale(hwnd);
                w.fit();
                w.paint();
            });
        }
        RAISE => {
            let handles: Vec<_> = WINDOWS.with(|l| l.borrow().iter().map(|w| w.win).collect());
            for h in handles {
                ShowWindow(h, SW_SHOWNORMAL);
                SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE);
            }
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

fn run() -> Result<(), String> {
    unsafe {
        let _graphics = GraphicsSession::start().ok_or("Windows 图像组件启动失败。")?;
        let mut configs = config::load()?;
        let class = wide(CLASS);
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hIcon: LoadIconW(instance, 1usize as _),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err("无法注册桌面贴图窗口。".into());
        }
        if configs.is_empty() {
            configs.push(Sticker::empty(200, 200));
        }
        for item in configs {
            if !make(item) {
                WINDOWS.with(|l| l.borrow_mut().clear());
                return Err("无法创建贴图，请检查可用内存。".into());
            }
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let windows = WINDOWS.with(|l| std::mem::take(&mut *l.borrow_mut()));
        for item in windows {
            DestroyWindow(item.win);
        }
        Ok(())
    }
}

fn main() {
    unsafe {
        if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--pick")) {
            use std::io::Write;
            let Some(raw) = std::env::args()
                .nth(2)
                .and_then(|s| s.parse::<usize>().ok())
            else {
                return;
            };
            let owner = raw as HWND;
            let mut name = [0u16; 64];
            let len = GetClassNameW(owner, name.as_mut_ptr(), 64);
            if len <= 0 || String::from_utf16_lossy(&name[..len as usize]) != CLASS {
                return;
            }
            let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
            if let Some(path) = dialog::open(owner) {
                let _ = std::io::stdout().write_all(path.as_bytes());
            }
            if com >= 0 {
                CoUninitialize();
            }
            return;
        }
        // 每个 Windows 会话只保留一份实例，重复启动时唤回已有贴图。
        let lock = CreateMutexW(null(), 0, wide(r"Local\DesktopSticker.Rust.2").as_ptr());
        if lock.is_null() {
            warn(null_mut(), "无法初始化桌面贴图。");
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let h = FindWindowW(wide(CLASS).as_ptr(), null());
            if !h.is_null() {
                PostMessageW(h, RAISE, 0, 0);
            }
            CloseHandle(lock);
            return;
        }
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        if let Err(e) = run() {
            warn(null_mut(), &e);
        }
        if com >= 0 {
            CoUninitialize();
        }
        CloseHandle(lock);
    }
}
