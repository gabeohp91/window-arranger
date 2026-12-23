//! Window Arranger: tiles the windows of each monitor by what every app needs.
//! Sắp xếp cửa sổ: xếp cửa sổ trên từng màn hình theo nhu cầu của từng ứng dụng.
//!
//! Runs in the background with a hidden window, a tray icon, global shortcuts, window-event hooks
//! and a settings window. Starting the exe again while it runs opens the settings window.
//! Chạy nền với một cửa sổ ẩn, biểu tượng ở khay, phím tắt toàn cục, móc sự kiện cửa sổ và một cửa
//! sổ cài đặt. Chạy lại tệp này khi đang chạy thì cửa sổ cài đặt mở ra.
//!
//! Command line / Tham số dòng lệnh:
//!   --settings | --settings-bg   open the settings window (without taking the foreground)
//!                                mở cửa sổ cài đặt (không giành tiền cảnh)
//!   --quit                       ask the running copy to exit / bảo bản đang chạy thoát
//!   --now | --all                arrange the current monitor / every monitor once
//!                                sắp xếp màn hình đang dùng / mọi màn hình một lần
//!   --dry [--all]                print the plan, move nothing / in phương án, không di chuyển gì
//!   --lang=en|vi                 interface language / ngôn ngữ giao diện
//!   --demo                       settings window with sample data only (no tray, no hooks)
//!                                chỉ mở cửa sổ cài đặt với dữ liệu mẫu (không khay, không móc)
//!   --export-icon <folder>       write the .ico files / ghi các tệp .ico
//!   --capture-ui <folder> [scale]  render the settings pages to .bmp / vẽ các trang cài đặt ra .bmp
//!   --only-title <prefix>        test mode: only windows whose title starts with the prefix exist,
//!                                no tray, no shortcuts, nothing saved
//!                                chế độ thử: chỉ thấy cửa sổ có tiêu đề bắt đầu bằng tiền tố,
//!                                không khay, không phím tắt, không lưu gì
//!   --keys                       with --only-title: register the shortcuts too
//!                                kèm --only-title: đăng ký cả phím tắt

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod arranger;
mod config;
mod desktops;
mod draw;
mod icon;
mod keys;
mod lang;
mod osd;
mod settings;
mod tray;
mod ui;
mod win;

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::mem::zeroed;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use layout::Role;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT, VK_LBUTTON,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    FindWindowW, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowThreadProcessId,
    KillTimer, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetTimer, TranslateMessage, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MOVESIZEEND, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MSG, SM_CMONITORS,
    SW_SHOW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_CLOSE, WM_CONTEXTMENU,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_HOTKEY, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

use arranger::{Arranger, Rescued, Seen, Lead, Shape};
use config::Config;
pub use keys::Command;
use keys::Hotkey;
use lang::{t, Lang};
use tray::{item, MenuInfo, Tray, WM_TRAY};
use ui::Page;

const CLASS: &str = "WindowArranger_Hidden";
const TEST_CLASS: &str = "WindowArranger_Test";
/// Same name as version 1.0, so the two never run together.
/// Trùng tên với bản 1.0 để hai bản không bao giờ chạy cùng lúc.
const MUTEX: &str = "Local\\SapXepCuaSo";
/// Open the settings window; `wparam` != 0 brings it to the foreground.
/// Mở cửa sổ cài đặt; `wparam` khác 0 thì đưa lên tiền cảnh.
const WM_OPEN_SETTINGS: u32 = WM_APP + 3;
/// Run a command (`wparam` = command code) in the running copy. / Chạy một lệnh trong bản đang chạy.
const WM_RUN: u32 = WM_APP + 4;

const TIMER_AUTO: usize = 1;
const TIMER_SETTLE: usize = 2;
const TIMER_VERIFY: usize = 3;
const TIMER_MOVED: usize = 4;
/// Look again at windows brought back to the middle. / Xem lại cửa sổ vừa đưa về giữa.
const TIMER_BACK: usize = 5;
/// Look at windows that just appeared. / Xem các cửa sổ vừa hiện.
const TIMER_FRESH: usize = 6;
/// After the monitors changed: look for windows left outside. / Sau khi đổi màn hình: tìm cửa sổ bị bỏ ngoài.
const TIMER_SWEEP: usize = 7;
/// Register the shortcuts again. / Đăng ký lại phím tắt.
const TIMER_KEYS: usize = 8;

/// Message Explorer sends when the taskbar is created again. / Thông điệp Explorer phát khi tạo lại thanh tác vụ.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Normal,
    /// `--demo`: sample data, nothing on the desktop changes. / dữ liệu mẫu, không thay đổi gì trên màn hình.
    Demo,
    /// `--only-title`: real arranging, only of test windows. / xếp thật nhưng chỉ cửa sổ thử.
    Test,
}

struct App {
    cfg: Config,
    arr: Arranger,
    hwnd: HWND,
    tray: Option<Tray>,
    mode: Mode,
    /// Windows just opened, to place once more after they settle. / Cửa sổ vừa mở, đặt lại khi chúng ổn định.
    pending: Vec<isize>,
    hooks: Vec<HWINEVENTHOOK>,
    /// `--demo` keeps its own "start with Windows" flag. / `--demo` giữ cờ khởi động riêng.
    demo_autostart: bool,
    /// Windows brought back, to look at again. / Cửa sổ vừa đưa về, chờ xem lại.
    rescues: Vec<Rescued>,
    /// Windows that just appeared, were restored or switched to, to check for size and position.
    /// Cửa sổ vừa hiện, vừa mở lại hoặc vừa được chuyển sang, chờ kiểm cỡ và vị trí.
    /// Each with the time to look at it. / Mỗi cửa sổ kèm lúc cần xem.
    fresh: Vec<(isize, Seen, Instant)>,
    /// Shortcuts are registered (normal use, or `--keys` in test mode).
    /// Có đăng ký phím tắt (dùng thường, hoặc `--keys` ở chế độ thử).
    keys_on: bool,
    /// Messages may show on the screen (normal use, or `--osd` in test mode).
    /// Lời báo được hiện trên màn hình (dùng thường, hoặc `--osd` ở chế độ thử).
    osd: bool,
    /// Shortcuts another program holds. / Phím tắt đang bị chương trình khác giữ.
    taken: Vec<Command>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static HIDDEN: Cell<isize> = const { Cell::new(0) };
    /// First request each waiting timer stands for, by timer id (see `debounce`).
    /// Yêu cầu đầu tiên của từng hẹn giờ đang chờ, theo mã hẹn giờ (xem `debounce`).
    static SINCE: Cell<[Option<Instant>; 9]> = const { Cell::new([None; 9]) };
    /// Window the user just moved or resized. / Cửa sổ người dùng vừa kéo hoặc đổi cỡ.
    static MOVED: Cell<isize> = const { Cell::new(0) };
}

/// Zero-terminated UTF-16 string for Windows. / Chuỗi UTF-16 kết thúc bằng 0 cho các hàm Windows.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Borrow the app state; `None` when it is busy (a re-entrant call) or not created.
/// Mượn trạng thái ứng dụng; `None` khi đang bận (gọi lồng nhau) hoặc chưa tạo.
fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

fn hidden() -> HWND {
    HIDDEN.with(|h| h.get()) as HWND
}

fn set_timer(id: usize, ms: u32) {
    let h = hidden();
    if !h.is_null() {
        unsafe {
            SetTimer(h, id, ms, None);
        }
    }
}

fn message_box(text: &str) {
    let (body, title) = (wide(text), wide(ui::app_name()));
    unsafe {
        MessageBoxW(
            null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
        );
    }
}

/// Tell the user something: inside the settings window when they are in it, else on the screen they
/// work on. / Báo cho người dùng: ngay trong cửa sổ cài đặt khi họ đang ở đó, không thì trên màn hình
/// họ đang làm việc.
fn notify(text: &str, warning: bool) {
    // Test mode stays quiet unless asked, not to flash messages at the user.
    // Chế độ thử im lặng trừ khi được yêu cầu, để không chớp lời báo trước mắt người dùng.
    let on_screen = with_app(|a| a.osd) == Some(true);
    if settings::in_front() || !on_screen {
        settings::say(text);
        return;
    }
    let fg = unsafe { GetForegroundWindow() };
    let mon = if fg.is_null() { win::monitor_at_cursor() } else { win::monitor_of(fg) };
    osd::show(text, warning, mon);
}

/// After every change: save the settings, check moved windows later, update the tray and the
/// settings window.
/// Sau mỗi thay đổi: lưu cài đặt, hẹn kiểm lại cửa sổ vừa di chuyển, cập nhật khay và cửa sổ cài đặt.
fn after_op() {
    let state = with_app(|a| {
        if a.cfg.dirty {
            if a.mode == Mode::Normal {
                config::save(&a.cfg);
            }
            a.cfg.dirty = false;
        }
        (
            a.tray,
            a.cfg.auto,
            a.arr.has_placed(),
            !a.pending.is_empty(),
            !a.rescues.is_empty(),
        )
    });
    if let Some((tray, auto, placed, pending, rescues)) = state {
        if let Some(tray) = tray {
            tray.update(auto);
        }
        if placed {
            set_timer(TIMER_VERIFY, 700);
        }
        if pending {
            debounce(TIMER_SETTLE, 1500, 1500);
        }
        if rescues {
            set_timer(TIMER_BACK, 450);
        }
    }
    settings::refresh();
}

pub fn run(cmd: Command) {
    let mut held: Option<String> = None;
    let message = with_app(|a| {
        if a.mode == Mode::Demo {
            if cmd == Command::ToggleAuto {
                a.cfg.auto = !a.cfg.auto;
            }
            return None;
        }
        match cmd {
            Command::ArrangeHere => {
                a.arr.arrange(&mut a.cfg, false, false, None);
                None
            }
            Command::ArrangeAll => {
                a.arr.arrange(&mut a.cfg, true, false, None);
                None
            }
            Command::Undo => {
                // Nothing may move these windows again behind the user's back. / Không để việc hẹn sẵn nào di chuyển lại các cửa sổ này.
                a.pending.clear();
                a.rescues.clear();
                (!a.arr.undo(&mut a.cfg)).then(|| t("Nothing to undo", "Không có gì để hoàn tác"))
            }
            Command::ToggleAuto => {
                a.cfg.auto = !a.cfg.auto;
                a.cfg.dirty = true;
                if a.cfg.auto {
                    let mon = a.arr.current_monitor();
                    let added = a.arr.auto_pass(&mut a.cfg, true, false, mon);
                    a.pending.extend(added);
                    Some(t("Auto arrange: on", "Tự động sắp xếp: bật"))
                } else {
                    Some(t("Auto arrange: off", "Tự động sắp xếp: tắt"))
                }
            }
            Command::Equalize => {
                a.arr.equalize(&mut a.cfg);
                None
            }
            Command::NextLayout => match a.arr.next_shape(&mut a.cfg) {
                Shape::Changed => None,
                Shape::Only => Some(t(
                    "No other layout for this number of windows",
                    "Không có kiểu chia nào khác cho số cửa sổ này",
                )),
                Shape::Fixed => Some(t(
                    "The layout is set to Fixed. Change it in Settings, Layout.",
                    "Đang chọn cách chia Cố định. Đổi ở Cài đặt, trang Bố cục.",
                )),
            },
            Command::BringBack => {
                match a.arr.back_target().and_then(|h| a.arr.bring_back(&mut a.cfg, h, true)) {
                    Some(job) => {
                        a.rescues.push(job);
                        None
                    }
                    None => Some(t("No window to bring back", "Không thấy cửa sổ nào để đưa về")),
                }
            }
            Command::Promote => match a.arr.this_window() {
                Some(h) if a.arr.is_held(h) => Some(t(
                    "You asked to leave this window alone.",
                    "Cửa sổ này đang được để yên.",
                )),
                Some(h) => match a.arr.promote(&mut a.cfg, h) {
                    Lead::Moved(None) => None,
                    Lead::Already(None) => {
                        Some(t("This window is already in the first cell.", "Cửa sổ này đang ở ô đầu rồi."))
                    }
                    Lead::Moved(Some(r)) | Lead::Already(Some(r)) => {
                        held = Some(format!(
                            "{} \"{}\". {}",
                            t("First among windows with the role", "Đứng đầu nhóm vai trò"),
                            ui::role_name(r),
                            t("Change its role for a bigger cell.", "Muốn ô lớn hơn thì đổi vai trò.")
                        ));
                        None
                    }
                    Lead::NotArranged => Some(cannot()),
                },
                None => Some(cannot()),
            },
            Command::Hold => match a.arr.this_window() {
                Some(h) => {
                    let on = !a.arr.is_held(h);
                    a.arr.hold(&mut a.cfg, h, on);
                    let name = window_name(h);
                    held = Some(if on {
                        format!("{} {name}", t("Left alone until it closes:", "Để yên tới khi đóng:"))
                    } else {
                        format!("{} {name}", released(a.cfg.auto))
                    });
                    None
                }
                None => Some(cannot()),
            },
        }
    })
    .flatten();
    after_op();
    if let Some(m) = held.as_deref().or(message) {
        notify(m, false);
    }
}

/// "This window" is not one to arrange. / "Cửa sổ này" không phải loại xếp được.
fn cannot() -> &'static str {
    t("The window in use is not one that can be arranged.", "Cửa sổ đang dùng không thuộc loại xếp được.")
}

fn released(auto: bool) -> &'static str {
    if auto {
        t("Arranged again:", "Được xếp trở lại:")
    } else {
        t("Joins the next arrange:", "Sẽ được xếp ở lần Sắp xếp tới:")
    }
}

/// A window in words: app and title. / Cửa sổ dạng chữ: ứng dụng và tiêu đề.
fn window_name(h: isize) -> String {
    let h = h as HWND;
    ui::window_name(&win::app_of(h), &win::title(h))
}

/// Let a window that was left alone be arranged again. / Cho một cửa sổ đang để yên được xếp lại.
pub fn release(h: isize) {
    let auto = with_app(|a| {
        if a.mode != Mode::Demo {
            a.arr.hold(&mut a.cfg, h, false);
        }
        a.cfg.auto
    });
    after_op();
    if let Some(auto) = auto {
        settings::say(&format!("{} {}", released(auto), window_name(h)));
    }
}

// ---------- shortcuts / phím tắt ----------

/// Switch the shortcuts off while the user presses a new one, and on again afterwards.
/// Tạm tắt phím tắt trong lúc người dùng bấm phím mới, xong thì bật lại.
pub fn pause_keys(pause: bool) {
    let Some((hwnd, on)) = with_app(|a| (a.hwnd, a.keys_on)) else {
        // Busy: try again shortly, the shortcuts must never stay off.
        // Đang bận: lát nữa thử lại, không bao giờ để phím tắt bị tắt luôn.
        if !pause {
            set_timer(TIMER_KEYS, 150);
        }
        return;
    };
    if !on {
        return;
    }
    if pause {
        unregister_hotkeys(hwnd);
    } else {
        register_hotkeys(hwnd);
    }
}

/// Switch the shortcuts on again once the keys just pressed are let go, so that choosing a shortcut
/// does not run its command. / Bật lại phím tắt khi các phím vừa bấm đã nhả, để việc chọn phím không
/// chạy luôn lệnh đó.
pub fn resume_keys() {
    set_timer(TIMER_KEYS, 60);
}

/// Give a command a new shortcut (`None` = no shortcut). Called while the shortcuts are paused.
/// Đặt phím mới cho một lệnh (`None` = không dùng phím). Gọi trong lúc phím tắt đang tạm tắt.
pub fn set_key(cmd: Command, key: Option<Hotkey>) -> Result<(), String> {
    let done = with_app(|a| {
        if let Some(k) = key {
            let other = Command::ALL.iter().map(|c| c.0).find(|c| *c != cmd && c.key(&a.cfg) == Some(k));
            if let Some(c) = other {
                return Err(format!("{k} {} \"{}\"", t("is already used for", "đang dùng cho"), c.name()));
            }
            if a.keys_on && !try_key(a.hwnd, k) {
                return Err(format!(
                    "{k} {}",
                    t("is used by Windows or another program", "đang bị Windows hoặc chương trình khác dùng")
                ));
            }
        }
        if key == Some(cmd.default_key()) {
            a.cfg.keys.remove(cmd.id());
        } else {
            a.cfg.keys.insert(cmd.id().to_string(), key);
        }
        a.cfg.dirty = true;
        Ok(())
    });
    after_op();
    done.unwrap_or(Ok(()))
}

/// Every shortcut back to its default. / Trả mọi phím tắt về mặc định.
pub fn reset_keys() {
    pause_keys(true);
    with_app(|a| {
        a.cfg.keys.clear();
        a.cfg.dirty = true;
    });
    resume_keys();
    after_op();
}

/// Change the settings. `relayout` = the windows follow at once: every monitor when auto mode is on,
/// else the monitors that were arranged before. When there is none, say that Arrange applies it.
/// Đổi cài đặt. `relayout` = cửa sổ đổi theo ngay: mọi màn hình khi bật tự động, không thì các màn hình
/// đã được xếp trước đó. Nếu không có màn hình nào như vậy thì nhắc bấm Sắp xếp để áp dụng.
pub fn edit_config(f: impl FnOnce(&mut Config), relayout: bool) {
    change(f, relayout, None);
}

fn change(f: impl FnOnce(&mut Config), relayout: bool, app: Option<&str>) {
    let applied = with_app(|a| {
        f(&mut a.cfg);
        a.cfg.dirty = true;
        if !relayout || a.mode == Mode::Demo {
            return true;
        }
        if a.cfg.auto {
            a.arr.auto_pass(&mut a.cfg, true, true, 0);
            return true;
        }
        a.arr.reapply(&mut a.cfg, app)
    });
    after_op();
    if applied == Some(false) {
        settings::say(t(
            "Saved. Press Arrange to apply it to the windows.",
            "Đã lưu. Bấm Sắp xếp để áp dụng cho cửa sổ.",
        ));
    }
}

/// Forget everything learned, for good. / Quên hẳn mọi thứ đã học.
pub fn forget() {
    with_app(|a| a.arr.forget());
    edit_config(|c| c.forget(), true);
}

pub fn set_role(app: &str, role: Option<Role>) {
    let name = app.to_string();
    let app = name.clone();
    change(
        move |c| {
            if !config::valid_name(&app) {
                return;
            }
            match role {
                Some(r) => {
                    c.roles.insert(app, r);
                }
                None => {
                    c.roles.remove(&app);
                }
            }
        },
        true,
        Some(&name),
    );
}

pub fn set_language(l: Lang) {
    edit_config(|c| c.language = l, false);
    lang::release();
    lang::set(l);
    after_op();
}

pub fn toggle_autostart() {
    let mode = with_app(|a| {
        if a.mode == Mode::Demo {
            a.demo_autostart = !a.demo_autostart;
        }
        a.mode
    });
    if mode == Some(Mode::Normal) {
        config::set_autostart(!config::autostart_on());
    }
    settings::refresh();
}

pub fn open_config_folder() {
    if with_app(|a| a.mode) != Some(Mode::Normal) {
        return;
    }
    let file = std::path::PathBuf::from(config::path_display());
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
        let (verb, target) = (wide("open"), wide(&dir.display().to_string()));
        unsafe {
            ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null(), null(), SW_SHOW);
        }
    }
}

/// Data for the settings window. / Dữ liệu cho cửa sổ cài đặt.
pub fn ui_data() -> Option<ui::UiData> {
    with_app(|a| {
        if a.mode == Mode::Demo {
            let mut d = ui::UiData::sample();
            d.cfg = a.cfg.clone();
            d.autostart = a.demo_autostart;
            return d;
        }
        let monitors = unsafe { GetSystemMetrics(SM_CMONITORS) }.max(1) as usize;
        let last = a.arr.last_fg;
        let list = a.arr.screens(&a.cfg);
        let current = list.iter().position(|s| s.current).unwrap_or(0);
        let screens: Vec<ui::Preview> = list
            .iter()
            .map(|s| {
                let mut p = match &s.plan {
                    Some(mp) => ui::Preview::from_plan(s.work, &mp.plan, &mp.tiles, last, monitors),
                    None => ui::Preview::empty(s.work, monitors),
                };
                p.primary = s.primary;
                p
            })
            .collect();
        ui::UiData {
            cfg: a.cfg.clone(),
            autostart: a.mode == Mode::Normal && config::autostart_on(),
            preview: screens.get(current).cloned(),
            current_screen: current,
            screens,
            desktop: desktops::info(a.arr.desktop()),
            open: win::open_apps(),
            last_app: a.arr.last_app().filter(|x| x != "?"),
            taken: a.taken.clone(),
            skipped: a.arr.skipped(&a.cfg),
            this: a.arr.this_window().map(|h| (window_name(h), a.arr.is_held(h))),
            back: a.arr.back_target().map(|h| {
                let h = h as HWND;
                let app = win::app_of(h);
                (if app == "?" { String::new() } else { app }, win::title(h))
            }),
            config_path: config::path_display(),
        }
    })
}

fn open_menu(hwnd: HWND, wparam: WPARAM) {
    // Do not hold the state while the menu is open. / Không giữ trạng thái trong lúc menu mở.
    let Some((info, testing)) = with_app(|a| {
        let app = a.arr.last_app().filter(|x| x != "?" && config::valid_name(x));
        let (role, overridden, default_role) = match &app {
            Some(x) => (
                a.cfg.role_of(x, true),
                a.cfg.roles.contains_key(x),
                a.cfg.default_role(x, true),
            ),
            None => (Role::Normal, false, Role::Normal),
        };
        let info = MenuInfo {
            keys: Command::ALL.map(|c| c.0.key_text(&a.cfg)),
            held: a.arr.this_window().map(|h| a.arr.is_held(h)),
            auto: a.cfg.auto,
            app,
            role,
            overridden,
            default_role,
        };
        (info, a.mode == Mode::Test)
    }) else {
        return;
    };
    let role_of = |code: u32| match code {
        item::ROLE_MAIN => Some(Role::Main),
        item::ROLE_NORMAL => Some(Role::Normal),
        item::ROLE_SIDE => Some(Role::Side),
        _ => Some(Role::Float),
    };
    // Test mode: the test says where, as x + y * 65536. / Chế độ thử: bài thử cho biết chỗ mở, dạng x + y * 65536.
    let at = testing.then_some(((wparam & 0xFFFF) as i32, (wparam >> 16 & 0xFFFF) as i32));
    match tray::show_menu(hwnd, &info, at) {
        item::ARRANGE => run(Command::ArrangeHere),
        item::ARRANGE_ALL => run(Command::ArrangeAll),
        item::NEXT => run(Command::NextLayout),
        item::RESET => run(Command::Equalize),
        item::UNDO => run(Command::Undo),
        item::BACK => run(Command::BringBack),
        item::AUTO => run(Command::ToggleAuto),
        item::PROMOTE => run(Command::Promote),
        item::HOLD => run(Command::Hold),
        code @ (item::ROLE_MAIN | item::ROLE_NORMAL | item::ROLE_SIDE | item::ROLE_FLOAT) => {
            if let Some(app) = &info.app {
                set_role(app, role_of(code));
            }
        }
        item::ROLE_DEFAULT => {
            if let Some(app) = &info.app {
                set_role(app, None);
            }
        }
        item::SETTINGS => settings::open(Some(Page::Overview), true),
        item::EXIT => unsafe {
            DestroyWindow(hwnd);
        },
        _ => {}
    }
}

fn mouse_down() -> bool {
    unsafe { GetAsyncKeyState(VK_LBUTTON as i32) < 0 }
}

fn on_timer(hwnd: HWND, id: usize) {
    unsafe {
        KillTimer(hwnd, id);
    }
    SINCE.with(|s| {
        let mut all = s.get();
        if let Some(x) = all.get_mut(id) {
            *x = None;
        }
        s.set(all);
    });
    match id {
        TIMER_AUTO => {
            // Wait until the mouse is released (a window may be dragged). / Đợi thả chuột (có thể đang kéo cửa sổ).
            if mouse_down() {
                set_timer(TIMER_AUTO, 300);
                return;
            }
            let done = with_app(|a| {
                if a.cfg.auto && a.mode != Mode::Demo {
                    let added = a.arr.auto_pass(&mut a.cfg, true, false, 0);
                    a.pending.extend(added);
                }
            });
            if done.is_none() {
                set_timer(TIMER_AUTO, 200);
                return;
            }
        }
        TIMER_SETTLE => {
            with_app(|a| {
                let list = std::mem::take(&mut a.pending);
                a.arr.settle(&list);
            });
        }
        TIMER_VERIFY => {
            with_app(|a| a.arr.verify(&mut a.cfg));
        }
        TIMER_MOVED => {
            if mouse_down() {
                set_timer(TIMER_MOVED, 150);
                return;
            }
            let h = MOVED.with(|m| m.replace(0));
            if h != 0 {
                with_app(|a| a.arr.on_user_moved(&mut a.cfg, h));
            }
        }
        TIMER_BACK => {
            let blocked = with_app(|a| {
                let mut blocked = false;
                let mut again = Vec::new();
                for mut job in std::mem::take(&mut a.rescues) {
                    let first = !job.again;
                    if !a.arr.check_back(&mut job) {
                        blocked = true;
                        if !job.by_user {
                            a.arr.give_up(job.h);
                        }
                    }
                    // Sent again (it was still maximized): look once more. / Gửi lại (còn phóng to): xem thêm một lần.
                    if first && job.again {
                        again.push(job);
                    }
                }
                a.rescues = again;
                blocked
            });
            if blocked == Some(true) {
                notify(
                    t(
                        "That window cannot be moved. It may run as administrator.",
                        "Không di chuyển được cửa sổ đó. Ứng dụng có thể đang chạy quyền quản trị.",
                    ),
                    true,
                );
            }
        }
        TIMER_KEYS => {
            // Still choosing one: it comes back when that ends. / Còn đang chọn phím: chọn xong sẽ bật lại.
            if settings::capturing() {
                return;
            }
            let keys = with_app(|a| Command::ALL.map(|c| c.0.key(&a.cfg)));
            let down = keys
                .into_iter()
                .flatten()
                .flatten()
                .any(|k| unsafe { GetAsyncKeyState(k.vk as i32) } < 0);
            if down {
                set_timer(TIMER_KEYS, 60);
                return;
            }
            pause_keys(false);
            settings::refresh();
        }
        TIMER_FRESH => {
            // The user may be dragging the window back right now. / Người dùng có thể đang tự kéo cửa sổ về.
            if mouse_down() {
                set_timer(TIMER_FRESH, 300);
                return;
            }
            let rescued = with_app(|a| {
                let mut any = false;
                let now = Instant::now();
                let (due, later) = std::mem::take(&mut a.fresh).into_iter().partition(|f| f.2 <= now);
                a.fresh = later;
                let due: Vec<(isize, Seen, Instant)> = due;
                for (h, seen, _) in due {
                    if let Some(job) = a.arr.check_seen(&mut a.cfg, h, seen) {
                        a.rescues.push(job);
                        any = true;
                    }
                }
                (any, next_look(a))
            });
            let rescued = match rescued {
                Some((any, next)) => {
                    if let Some(ms) = next {
                        set_timer(TIMER_FRESH, ms);
                    }
                    Some(any)
                }
                None => {
                    set_timer(TIMER_FRESH, 200);
                    None
                }
            };
            // Runs after every window switch: skip the rest when nothing moved.
            // Chạy sau mỗi lần chuyển cửa sổ: không có gì di chuyển thì bỏ qua phần còn lại.
            if rescued == Some(false) {
                return;
            }
        }
        TIMER_SWEEP => {
            with_app(|a| {
                if a.mode != Mode::Demo && a.cfg.rescue_new {
                    let jobs = a.arr.sweep_lost(&mut a.cfg);
                    a.rescues.extend(jobs);
                }
            });
        }
        _ => return,
    }
    after_op();
}

/// Look at a window a moment later, once it has settled, in case it cannot be seen.
/// Xem lại một cửa sổ sau giây lát, khi nó đã ổn định, phòng khi không nhìn thấy nó.
fn watch(h: isize, seen: Seen) {
    let next = with_app(|a| {
        if !a.cfg.rescue_new || a.mode == Mode::Demo {
            return None;
        }
        // Every window has its own time, so that others coming and going do not put it off.
        // Mỗi cửa sổ có hạn riêng, để các cửa sổ khác ra vào không làm nó bị hoãn.
        let at = Instant::now() + Duration::from_millis(700);
        match a.fresh.iter_mut().find(|f| f.0 == h) {
            Some(f) => {
                f.1 = f.1.max(seen);
                f.2 = at;
            }
            None => a.fresh.push((h, seen, at)),
        }
        next_look(a)
    });
    if let Some(Some(ms)) = next {
        set_timer(TIMER_FRESH, ms);
    }
}

/// Time until the first window in `fresh` is due. / Còn bao lâu tới hạn xem cửa sổ đầu tiên trong `fresh`.
fn next_look(a: &App) -> Option<u32> {
    let at = a.fresh.iter().map(|f| f.2).min()?;
    Some(at.saturating_duration_since(Instant::now()).as_millis() as u32 + 15)
}

/// Start a timer that each new request puts off, but not for ever: once the first request is `cap` ms
/// old it is left to run. A program that keeps showing and hiding a window must not hold everything up.
/// Hẹn giờ mà mỗi yêu cầu mới lại lùi thêm, nhưng không lùi mãi: khi yêu cầu đầu đã được `cap` mili giây
/// thì để yên cho nó chạy. Một chương trình cứ hiện rồi ẩn cửa sổ không được làm mọi việc phải chờ.
fn debounce(id: usize, ms: u32, cap: u64) {
    let since = SINCE.with(|s| {
        let mut all = s.get();
        let first = *all[id].get_or_insert_with(Instant::now);
        s.set(all);
        first.elapsed()
    });
    // The second part only guards against a timer that was lost. / Vế sau chỉ phòng khi mất hẹn giờ.
    if since < Duration::from_millis(cap) || since > Duration::from_millis(cap + 5000) {
        set_timer(id, ms);
    }
}

fn auto_soon() {
    debounce(TIMER_AUTO, 450, 750);
}

fn on_event(event: u32, hwnd: HWND) {
    let h = hwnd as isize;
    let top = || unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::GetAncestor(
            hwnd,
            windows_sys::Win32::UI::WindowsAndMessaging::GA_ROOT,
        ) == hwnd
    };
    // Busy (inside another operation): assume it matters and look again later.
    // Đang bận (giữa một thao tác khác): coi như đáng quan tâm và xem lại sau.
    let auto = || with_app(|a| a.cfg.auto && a.mode != Mode::Demo).unwrap_or(true);
    match event {
        EVENT_SYSTEM_FOREGROUND => {
            with_app(|a| a.arr.note_foreground(hwnd));
            watch(h, Seen::Focused);
        }
        EVENT_SYSTEM_MINIMIZEEND => {
            watch(h, Seen::Restored);
            if top() && auto() {
                auto_soon();
            }
        }
        EVENT_SYSTEM_MOVESIZEEND => {
            if auto() {
                MOVED.with(|m| m.set(h));
                set_timer(TIMER_MOVED, 120);
            }
        }
        EVENT_OBJECT_LOCATIONCHANGE => {
            if with_app(|a| a.cfg.auto && a.mode != Mode::Demo && a.arr.location_matters(h)) == Some(true) {
                auto_soon();
            }
        }
        EVENT_OBJECT_NAMECHANGE => {
            // A window that gets its title late becomes a real app window only now.
            // Cửa sổ có tiêu đề muộn chỉ lúc này mới thành cửa sổ ứng dụng thật.
            if top()
                && with_app(|a| a.cfg.auto && a.mode != Mode::Demo && !a.arr.known(h)) == Some(true)
                && win::eligible(hwnd)
                // One that changes its title all the time would hold up every other window.
                // Cửa sổ đổi tiêu đề liên tục sẽ làm mọi cửa sổ khác phải chờ.
                && with_app(|a| !a.arr.ignored(&a.cfg, h)) == Some(true)
            {
                auto_soon();
            }
        }
        EVENT_OBJECT_DESTROY => {
            if with_app(|a| a.cfg.auto && a.arr.known(h)).unwrap_or(true) {
                auto_soon();
            }
        }
        EVENT_OBJECT_SHOW => {
            if !top() {
                return;
            }
            // A new window may open too big or outside the screens: look at it once it has settled.
            // Cửa sổ mới có thể mở quá to hoặc ra ngoài màn hình: xem lại khi nó đã ổn định.
            watch(h, Seen::New);
            if auto() {
                auto_soon();
            }
        }
        _ => {
            with_app(|a| a.arr.note_hidden(h));
            if top() && auto() {
                auto_soon();
            }
        }
    }
}

unsafe extern "system" fn event_hook(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // Only whole windows (OBJID_WINDOW, CHILDID_SELF). / Chỉ cửa sổ nguyên vẹn (OBJID_WINDOW, CHILDID_SELF).
    if object != 0 || child != 0 || hwnd.is_null() {
        return;
    }
    let raw = hwnd as isize;
    let _ = catch_unwind(move || on_event(event, raw as HWND));
}

fn install_hooks() -> Vec<HWINEVENTHOOK> {
    let ranges = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
        (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    ];
    ranges
        .iter()
        .map(|&(from, to)| unsafe {
            SetWinEventHook(
                from,
                to,
                null_mut(),
                Some(event_hook),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        })
        .filter(|h| !h.is_null())
        .collect()
}

fn try_key(hwnd: HWND, k: Hotkey) -> bool {
    const PROBE: i32 = 100;
    unsafe {
        let ok = RegisterHotKey(hwnd, PROBE, k.mods | MOD_NOREPEAT, k.vk as u32) != 0;
        if ok {
            UnregisterHotKey(hwnd, PROBE);
        }
        ok
    }
}

/// Register the shortcuts; returns the ones taken by another program.
/// Đăng ký phím tắt; trả về các phím đã bị chương trình khác chiếm.
fn register_hotkeys(hwnd: HWND) -> Vec<String> {
    let keys = with_app(|a| Command::ALL.map(|c| (c.0, c.0.key(&a.cfg)))).into_iter().flatten();
    let mut taken = Vec::new();
    for (cmd, key) in keys {
        let Some(k) = key else { continue };
        let ok = unsafe { RegisterHotKey(hwnd, cmd.code() as i32, k.mods | MOD_NOREPEAT, k.vk as u32) };
        if ok == 0 {
            taken.push((cmd, k.to_string()));
        }
    }
    with_app(|a| a.taken = taken.iter().map(|x| x.0).collect());
    taken.into_iter().map(|x| x.1).collect()
}

fn unregister_hotkeys(hwnd: HWND) {
    for (cmd, _, _) in Command::ALL {
        unsafe {
            UnregisterHotKey(hwnd, cmd.code() as i32);
        }
    }
}

unsafe extern "system" fn hidden_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match catch_unwind(AssertUnwindSafe(|| handle_hidden(hwnd, msg, wparam, lparam))) {
        Ok(r) => r,
        Err(_) => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn handle_hidden(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            match lparam as u32 & 0xFFFF {
                WM_LBUTTONUP => run(Command::ArrangeHere),
                WM_RBUTTONUP | WM_CONTEXTMENU => open_menu(hwnd, wparam),
                _ => {}
            }
            0
        }
        WM_HOTKEY | WM_RUN => {
            if let Some(cmd) = Command::from_code(wparam) {
                run(cmd);
            }
            0
        }
        WM_OPEN_SETTINGS => {
            settings::open(None, wparam != 0);
            0
        }
        WM_TIMER => {
            on_timer(hwnd, wparam);
            0
        }
        WM_DISPLAYCHANGE => {
            set_timer(TIMER_AUTO, 1500);
            set_timer(TIMER_SWEEP, 2500);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DESTROY => {
            settings::close();
            if let Some(app) = APP.with(|a| a.borrow_mut().take()) {
                for h in app.hooks {
                    UnhookWinEvent(h);
                }
                unregister_hotkeys(hwnd);
                if app.mode == Mode::Normal {
                    config::save(&app.cfg);
                }
                if let Some(tray) = app.tray {
                    tray.remove();
                }
            }
            PostQuitMessage(0);
            0
        }
        _ => {
            let created = TASKBAR_CREATED.load(Ordering::Relaxed);
            if created != 0 && msg == created {
                if let Some((Some(tray), auto)) = with_app(|a| (a.tray, a.cfg.auto)) {
                    tray.add(auto);
                }
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

fn find_running() -> HWND {
    let class = wide(CLASS);
    unsafe { FindWindowW(class.as_ptr(), null()) }
}

/// Arrange once without staying in the background (`--now`, `--all`, `--dry`). Nothing is saved.
/// Sắp xếp một lần rồi thoát (`--now`, `--all`, `--dry`). Không lưu gì.
fn one_shot(all: bool, dry: bool) {
    desktops::init();
    let mut cfg = config::load();
    let mut arr = Arranger::default();
    let result = arr.arrange(&mut cfg, all, dry, None);
    if dry {
        let out = std::io::stdout();
        let mut out = out.lock();
        let desk = desktops::info(arr.desktop()).map(|d| format!(" · {}", d.label())).unwrap_or_default();
        let _ = writeln!(
            out,
            "# {} {} · {} {}{desk}",
            ui::app_name(),
            env!("CARGO_PKG_VERSION"),
            result.len(),
            t("windows", "cửa sổ")
        );
        for (w, r) in &result {
            let _ = writeln!(
                out,
                "{:>6},{:>6} {:>5}x{:<5} {:<22} {:<7} {}",
                r.x,
                r.y,
                r.w,
                r.h,
                w.app,
                w.role.code(),
                w.title
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();

    if let Some(code) = args.iter().find_map(|a| a.strip_prefix("--lang=")) {
        lang::force(code == "vi");
    }
    if flag("--export-icon") {
        let ok = value("--export-icon").is_some_and(|d| icon::export(&d).is_ok());
        std::process::exit(if ok { 0 } else { 1 });
    }
    if flag("--capture-ui") {
        let scale = args
            .iter()
            .position(|a| a == "--capture-ui")
            .and_then(|i| args.get(i + 2))
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|s| (0.5..=4.0).contains(s))
            .unwrap_or(1.5);
        let ok = value("--capture-ui").is_some_and(|d| settings::capture(&d, scale).is_ok());
        std::process::exit(if ok { 0 } else { 1 });
    }

    let test_prefix = value("--only-title");
    let mode = if flag("--demo") {
        Mode::Demo
    } else if test_prefix.is_some() {
        Mode::Test
    } else {
        Mode::Normal
    };
    if let Some(p) = &test_prefix {
        let _ = win::ONLY_TITLE.set(p.clone());
    }

    if mode == Mode::Normal {
        if flag("--quit") {
            let h = find_running();
            if !h.is_null() {
                unsafe {
                    PostMessageW(h, WM_CLOSE, 0, 0);
                }
            }
            return;
        }
        let once = flag("--now") || flag("--all") || flag("--dry");
        if once {
            let all = flag("--all");
            let running = find_running();
            if !flag("--dry") && !running.is_null() {
                let cmd = if all { Command::ArrangeAll } else { Command::ArrangeHere };
                unsafe {
                    PostMessageW(running, WM_RUN, cmd.code(), 0);
                }
                return;
            }
            if !flag("--lang=en") && !flag("--lang=vi") {
                lang::set(config::load().language);
            }
            one_shot(all, flag("--dry"));
            return;
        }
    }

    unsafe {
        if mode == Mode::Normal {
            // Only one copy: two arrangers would fight over the windows. The second copy only asks
            // the first to open its settings window.
            // Chỉ một bản chạy: hai bộ xếp sẽ giành nhau cửa sổ. Bản thứ hai chỉ bảo bản đầu mở cửa
            // sổ cài đặt.
            let name = wide(MUTEX);
            let mutex = CreateMutexW(null(), 0, name.as_ptr());
            if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
                let running = find_running();
                if running.is_null() {
                    let cfg = config::load();
                    lang::set(cfg.language);
                    message_box(t(
                        "Window Arranger 1.0 (SapXep.exe) is still running. Exit it from its tray icon, then start this version again.",
                        "Sắp xếp cửa sổ bản 1.0 (SapXep.exe) đang chạy. Hãy thoát bản đó ở khay hệ thống rồi mở lại bản này.",
                    ));
                } else {
                    let mut pid = 0u32;
                    GetWindowThreadProcessId(running, &mut pid);
                    AllowSetForegroundWindow(pid);
                    PostMessageW(running, WM_OPEN_SETTINGS, !flag("--settings-bg") as usize, 0);
                }
                return;
            }
        }

        let cfg = match mode {
            Mode::Normal => config::load(),
            Mode::Demo => ui::UiData::sample().cfg,
            Mode::Test => Config::default(),
        };
        if !args.iter().any(|a| a.starts_with("--lang=")) {
            lang::set(cfg.language);
        }

        let module = GetModuleHandleW(null());
        let class = wide(if mode == Mode::Test { TEST_CLASS } else { CLASS });
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(hidden_proc);
        wc.hInstance = module;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let title = wide(ui::app_name());
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        HIDDEN.with(|h| h.set(hwnd as isize));
        let name = wide("TaskbarCreated");
        TASKBAR_CREATED.store(RegisterWindowMessageW(name.as_ptr()), Ordering::Relaxed);

        let tray = (mode == Mode::Normal).then(|| {
            let tray = Tray::new(hwnd);
            tray.add(cfg.auto);
            tray
        });
        let mut app = App {
            cfg,
            arr: Arranger::default(),
            hwnd,
            tray,
            mode,
            pending: Vec::new(),
            hooks: Vec::new(),
            demo_autostart: true,
            rescues: Vec::new(),
            fresh: Vec::new(),
            keys_on: mode == Mode::Normal || (mode == Mode::Test && flag("--keys")),
            osd: mode != Mode::Test || flag("--osd"),
            taken: Vec::new(),
        };
        let keys_on = app.keys_on;
        if mode != Mode::Demo {
            desktops::init();
            // Record what is on screen now, move nothing. / Ghi nhận hiện trạng, không di chuyển gì.
            app.arr.auto_pass(&mut app.cfg, false, false, 0);
            app.arr.note_foreground(GetForegroundWindow());
            app.hooks = install_hooks();
        }
        if app.cfg.dirty && mode == Mode::Normal {
            // Settings imported from version 1.0. / Cài đặt vừa lấy từ bản 1.0.
            config::save(&app.cfg);
        }
        app.cfg.dirty = false;
        let _ = app.hwnd;
        APP.with(|a| *a.borrow_mut() = Some(app));

        if keys_on {
            let taken = register_hotkeys(hwnd);
            if !taken.is_empty() {
                let text = format!(
                    "{} {}. {}",
                    t("Shortcuts used by another program:", "Phím tắt đã bị chương trình khác dùng:"),
                    taken.join(", "),
                    t("Change them in Settings, Shortcuts.", "Đổi phím ở Cài đặt, trang Phím tắt.")
                );
                notify(&text, true);
            }
        }
        if mode == Mode::Demo {
            settings::set_quit_on_close(true);
            settings::open(Some(Page::Overview), !flag("--settings-bg"));
        } else if flag("--settings") || flag("--settings-bg") {
            PostMessageW(hwnd, WM_OPEN_SETTINGS, flag("--settings") as usize, 0);
        }

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if mode == Mode::Demo {
            APP.with(|a| a.borrow_mut().take());
        }
    }
}
