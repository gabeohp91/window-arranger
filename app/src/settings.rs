//! The settings window: takes the mouse and keyboard, calls `ui::paint` to draw, and applies what
//! the user picks. Runs on the same thread as the arranger.
//! Cửa sổ cài đặt: nhận chuột và bàn phím, gọi `ui::paint` để vẽ, và áp dụng lựa chọn của người
//! dùng. Chạy trên cùng luồng với bộ xếp.

use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use layout::Role;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, EndPaint, InvalidateRect, HDC, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, VK_BACK, VK_CONTROL, VK_DELETE, VK_LWIN, VK_MENU, VK_RWIN,
    VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_NEXT, VK_PRIOR, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB,
    VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, GetClientRect, GetForegroundWindow, IsIconic, KillTimer, LoadCursorW, MessageBoxW,
    PostQuitMessage,
    RegisterClassW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW,
    ShowWindow, SystemParametersInfoW, TrackPopupMenu, HICON, IDC_ARROW, MF_CHECKED, MF_SEPARATOR,
    MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO, IDYES, MF_STRING, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SW_RESTORE, SW_SHOW,
    HWND_BOTTOM, SWP_NOSIZE, SWP_SHOWWINDOW, TPM_NONOTIFY, TPM_RETURNCMD, WM_ACTIVATE, WM_CLOSE, WM_DESTROY,
    WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_PAINT, WM_SETICON, WM_SYSCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW, WS_CAPTION,
    WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
};

use crate::draw::{palette, start_gdiplus, Fonts, Painter, Surface};
use crate::icon::{make_hicon, render};
use crate::keys::Hotkey;
use crate::lang::t;
use crate::ui::{self, Action, Hit, Page, UiData, ViewState, H, W};
use crate::{wide, Command};

const CLASS: &str = "WindowArranger_Settings";
const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
const WM_MOUSELEAVE: u32 = 0x02A3;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
/// Refresh the preview and the app list while the window is open.
/// Làm mới hình xem trước và danh sách ứng dụng khi cửa sổ đang mở.
const TIMER_REFRESH: usize = 1;
/// How long a message stays in the window. / Một lời báo hiện trong cửa sổ bao lâu.
const TOAST: Duration = Duration::from_secs(4);

/// `--demo`: closing the window ends the program. / `--demo`: đóng cửa sổ là thoát chương trình.
static QUIT_ON_CLOSE: AtomicBool = AtomicBool::new(false);

struct Window {
    hwnd: HWND,
    scale: f32,
    dark: bool,
    fonts: Fonts,
    st: ViewState,
    hits: Vec<Hit>,
    /// Every control in Tab order, also those scrolled out of view. / Mọi điều khiển theo thứ tự Tab, kể cả phần đang cuộn khuất.
    tabs: Vec<Action>,
    max_scroll: f32,
    bar: Option<ui::ScrollBar>,
    /// Dragging the scroll bar: where the thumb was grabbed, in real pixels.
    /// Đang kéo thanh cuộn: chỗ nắm trên con trượt, theo điểm ảnh thật.
    drag: Option<f32>,
    /// When the message disappears. / Lúc lời báo biến mất.
    toast_end: Option<Instant>,
    tracking: bool,
    data: Option<UiData>,
    /// Data must be read again before the next paint. / Phải đọc lại dữ liệu trước lần vẽ tới.
    stale: bool,
    icons: [HICON; 2],
}

thread_local! {
    static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) };
}

pub fn set_quit_on_close(on: bool) {
    QUIT_ON_CLOSE.store(on, Ordering::Relaxed);
}

fn with<T>(f: impl FnOnce(&mut Window) -> T) -> Option<T> {
    WINDOW.with(|w| w.try_borrow_mut().ok()?.as_mut().map(f))
}

fn invalidate(hwnd: HWND) {
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}

fn title() -> &'static str {
    t("Window Arranger settings", "Cài đặt Sắp xếp cửa sổ")
}

/// Something changed: read the data again and redraw, if the window is open.
/// Có thay đổi: đọc lại dữ liệu và vẽ lại, nếu cửa sổ đang mở.
pub fn refresh() {
    if let Some(hwnd) = with(|w| {
        w.stale = true;
        w.hwnd
    }) {
        let text = wide(title());
        unsafe {
            SetWindowTextW(hwnd, text.as_ptr());
        }
        invalidate(hwnd);
    }
}

/// The settings window is the one the user is in. / Người dùng đang ở trong cửa sổ cài đặt.
pub fn in_front() -> bool {
    with(|w| w.hwnd).is_some_and(|h| unsafe { GetForegroundWindow() == h })
}

/// Show a short message at the bottom of the window, if it is open.
/// Hiện một lời báo ngắn ở đáy cửa sổ, nếu cửa sổ đang mở.
pub fn say(text: &str) {
    if let Some(hwnd) = with(|w| {
        w.st.toast = Some(text.to_string());
        w.toast_end = Some(Instant::now() + TOAST);
        w.hwnd
    }) {
        invalidate(hwnd);
    }
}

/// Windows uses the dark theme for apps. / Windows đang dùng giao diện tối cho ứng dụng.
pub fn dark_mode() -> bool {
    let (key, name) = (
        wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        wide("AppsUseLightTheme"),
    );
    let mut value: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        )
    };
    code == 0 && value == 0
}

fn apply_frame(hwnd: HWND, dark: bool) {
    let on: i32 = dark as i32;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&on as *const i32).cast(),
            4,
        );
    }
}

/// Drawing scale: the monitor's, or less when the window would not fit its work area.
/// Tỉ lệ vẽ: theo màn hình, hoặc nhỏ hơn khi cửa sổ không vừa vùng làm việc.
fn fit_scale(dpi: u32, work: (i32, i32)) -> f32 {
    let (fw, fh) = window_size(dpi, 0.0); // frame and title bar only / chỉ khung và thanh tiêu đề
    let room = ((work.0 - fw) as f32 / W).min((work.1 - fh) as f32 / H);
    (dpi as f32 / 96.0).min(room).max(0.75)
}

fn work_size(hwnd: HWND) -> (i32, i32) {
    let r = crate::win::work_area(crate::win::monitor_of(hwnd));
    (r.w, r.h)
}

fn window_size(dpi: u32, s: f32) -> (i32, i32) {
    let mut r = RECT {
        left: 0,
        top: 0,
        right: (W * s).round() as i32,
        bottom: (H * s).round() as i32,
    };
    unsafe {
        AdjustWindowRectExForDpi(&mut r, STYLE, 0, 0, dpi);
    }
    (r.right - r.left, r.bottom - r.top)
}

fn set_icons(hwnd: HWND, scale: f32) -> [HICON; 2] {
    let mut icons = [null_mut(); 2];
    for (i, (kind, size)) in [(1usize, 32.0f32), (0usize, 16.0)].into_iter().enumerate() {
        let icon = make_hicon(&render((size * scale) as i32, true));
        unsafe {
            SendMessageW(hwnd, WM_SETICON, kind, icon as isize);
        }
        icons[i] = icon;
    }
    icons
}

/// Open the settings window (or bring the open one forward). `activate = false`: do not take the
/// foreground.
/// Mở cửa sổ cài đặt (hoặc đưa cửa sổ đang mở lên). `activate = false`: không giành tiền cảnh.
pub fn open(page: Option<Page>, activate: bool) {
    if let Some(hwnd) = with(|w| {
        if let Some(p) = page {
            w.st.page = p;
            w.st.skipped = false;
            w.st.scroll = 0.0;
        }
        w.stale = true;
        w.hwnd
    }) {
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            if activate {
                SetForegroundWindow(hwnd);
            }
        }
        invalidate(hwnd);
        return;
    }

    start_gdiplus();
    unsafe {
        let module = GetModuleHandleW(null());
        let class = wide(CLASS);
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = module;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);

        let dpi = GetDpiForSystem();
        let mut work = RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
        let (w, h) = window_size(dpi, fit_scale(dpi, (work.right - work.left, work.bottom - work.top)));
        let x = work.left + ((work.right - work.left - w) / 2).max(0);
        let y = work.top + ((work.bottom - work.top - h) / 2).max(0);
        let text = wide(title());
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            text.as_ptr(),
            STYLE,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        // The monitor holding the window may use another scale. / Màn hình đặt cửa sổ có thể có tỉ lệ khác.
        let real = GetDpiForWindow(hwnd).max(96);
        let scale = fit_scale(real, work_size(hwnd));
        let size = window_size(real, scale);
        if size != (w, h) {
            let (w, h) = size;
            SetWindowPos(hwnd, null_mut(), 0, 0, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE);
        }
        let dark = dark_mode();
        apply_frame(hwnd, dark);
        let icons = set_icons(hwnd, scale);
        let window = Window {
            hwnd,
            scale,
            dark,
            fonts: Fonts::new(scale),
            st: ViewState::new(page.unwrap_or(Page::Overview)),
            hits: Vec::new(),
            tabs: Vec::new(),
            max_scroll: 0.0,
            bar: None,
            drag: None,
            toast_end: None,
            tracking: false,
            data: None,
            stale: true,
            icons,
        };
        WINDOW.with(|w| *w.borrow_mut() = Some(window));
        SetTimer(hwnd, TIMER_REFRESH, 1000, None);
        if activate {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        } else {
            // In the background means behind everything, out of the way of the user's next click.
            // Mở nền nghĩa là nằm dưới mọi cửa sổ, không chắn cú bấm kế tiếp của người dùng.
            let flags = SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags);
        }
    }
}

fn paint_window(hwnd: HWND) {
    // Read the data first, without holding the window state: reading it borrows the app state.
    // Đọc dữ liệu trước, không giữ trạng thái cửa sổ: việc đọc cần mượn trạng thái ứng dụng.
    if with(|w| w.stale || w.data.is_none()) == Some(true) {
        if let Some(d) = crate::ui_data() {
            with(|w| {
                w.data = Some(d);
                w.stale = false;
            });
        }
    }
    unsafe {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc: HDC = BeginPaint(hwnd, &mut ps);
        let mut r: RECT = zeroed();
        GetClientRect(hwnd, &mut r);
        let (w, h) = (r.right.max(1), r.bottom.max(1));
        with(|win| {
            let Some(d) = win.data.as_ref() else { return };
            let Some(surface) = Surface::new(w, h) else { return };
            let painted = {
                let p = Painter::new(&surface, win.scale, palette(win.dark), &win.fonts);
                ui::paint(&p, d, &win.st)
            };
            BitBlt(hdc, 0, 0, w, h, surface.hdc, 0, 0, SRCCOPY);
            win.hits = painted.hits;
            win.tabs = painted.tabs;
            win.bar = painted.bar;
            win.max_scroll = painted.max_scroll;
            win.st.scroll = win.st.scroll.clamp(0.0, painted.max_scroll);
        });
        EndPaint(hwnd, &ps);
    }
}

fn point(lparam: LPARAM) -> (i32, i32) {
    (
        (lparam & 0xFFFF) as i16 as i32,
        ((lparam >> 16) & 0xFFFF) as i16 as i32,
    )
}

fn hit_at(w: &Window, at: (i32, i32)) -> Option<usize> {
    w.hits.iter().position(|h| h.contains(at))
}

/// Move the focus with Tab and scroll the app list so that the focused row is in view.
/// Chuyển tiêu điểm bằng Tab và cuộn danh sách ứng dụng để thấy dòng đang có tiêu điểm.
fn move_focus(w: &mut Window, back: bool) {
    let n = w.tabs.len();
    if n == 0 {
        return;
    }
    let at = w.st.focus.as_ref().and_then(|f| w.tabs.iter().position(|a| a == f));
    let next = match (at, back) {
        (None, false) => 0,
        (None, true) => n - 1,
        (Some(i), false) => (i + 1) % n,
        (Some(i), true) => (i + n - 1) % n,
    };
    let action = w.tabs[next].clone();
    if let Some(d) = &w.data {
        w.st.scroll = ui::scroll_to(d, &action, w.st.scroll).clamp(0.0, w.max_scroll);
    }
    w.st.focus = Some(action);
}

/// Ask before throwing away what cannot be brought back. / Hỏi trước khi bỏ thứ không lấy lại được.
fn confirm(hwnd: HWND, text: &str) -> bool {
    let (body, caption) = (wide(text), wide(title()));
    unsafe {
        MessageBoxW(
            hwnd,
            body.as_ptr(),
            caption.as_ptr(),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) == IDYES
    }
}

/// Show a menu right under the clicked area; returns the chosen code (0 when none).
/// Hiện một menu ngay dưới vùng vừa bấm; trả về mã mục được chọn (0 nếu không chọn).
fn menu_at(hwnd: HWND, hit: &Hit, items: &[(u32, String, bool)]) -> u32 {
    unsafe {
        let menu = CreatePopupMenu();
        for (code, text, checked) in items {
            if *code == 0 {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                continue;
            }
            let text = wide(text);
            let flags = if *checked { MF_STRING | MF_CHECKED } else { MF_STRING };
            AppendMenuW(menu, flags, *code as usize, text.as_ptr());
        }
        let mut at = POINT {
            x: hit.x,
            y: hit.y + hit.h + 2,
        };
        ClientToScreen(hwnd, &mut at);
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, at.x, at.y, 0, hwnd, null());
        DestroyMenu(menu);
        chosen as u32
    }
}

/// Do what the clicked area stands for. The window state is not held while a menu is open.
/// Thực hiện việc gắn với vùng vừa bấm. Không giữ trạng thái cửa sổ trong lúc menu mở.
fn act(hwnd: HWND, hit: Hit) {
    if !matches!(hit.action, Action::Key(_)) {
        end_capture();
    }
    match hit.action.clone() {
        Action::Page(page) => {
            with(|w| {
                w.st.page = page;
                w.st.skipped = false;
                w.st.scroll = 0.0;
                w.st.focus = None;
                w.stale = true;
            });
        }
        Action::ToggleAuto => crate::run(Command::ToggleAuto),
        Action::ArrangeHere => crate::run(Command::ArrangeHere),
        Action::ArrangeAll => crate::run(Command::ArrangeAll),
        Action::NextLayout => crate::run(Command::NextLayout),
        Action::Undo => crate::run(Command::Undo),
        Action::Gap(g) => crate::edit_config(|c| c.gap = g, true),
        Action::Language(l) => crate::set_language(l),
        Action::Autostart => crate::toggle_autostart(),
        Action::Equalize => crate::run(Command::Equalize),
        Action::Hold => crate::run(Command::Hold),
        Action::Release(h) => crate::release(h),
        Action::ShowSkipped(on) => {
            with(|w| {
                w.st.page = Page::Apps;
                w.st.skipped = on;
                w.st.scroll = 0.0;
                w.st.focus = None;
                w.stale = true;
            });
        }
        Action::Key(cmd) => {
            let on = with(|w| {
                let on = w.st.capture != Some(cmd);
                let was = w.st.capture.is_some();
                w.st.capture = on.then_some(cmd);
                (on, was)
            });
            // Off while a new key is pressed, so that the keys in use reach this window too.
            // Tạm tắt trong lúc bấm phím mới, để các phím đang dùng cũng tới được cửa sổ này.
            match on {
                Some((true, false)) => crate::pause_keys(true),
                Some((false, _)) => crate::pause_keys(false),
                _ => {}
            }
        }
        Action::KeyDefault(cmd) => apply_key(cmd, Some(cmd.default_key())),
        Action::KeysDefault => crate::reset_keys(),
        Action::Style(s) => crate::edit_config(|c| c.set_style(s), true),
        Action::KeepPosition => crate::edit_config(|c| c.keep_position = !c.keep_position, true),
        Action::SkipSmall => crate::edit_config(|c| c.skip_small = !c.skip_small, true),
        Action::MaxTiles(n) => crate::edit_config(|c| c.max_tiles = n, true),
        Action::Forget => {
            let Some(cfg) = with(|w| w.data.as_ref().map(|d| d.cfg.clone())).flatten() else {
                return;
            };
            if cfg.weights.is_empty() && cfg.mins.is_empty() && cfg.shapes.is_empty() {
                say(t("Nothing has been learned yet.", "Chưa học được gì để xoá."));
            } else if confirm(
                hwnd,
                t(
                    "Forget the learned ratios, minimum sizes and chosen layouts?\nThis cannot be undone.",
                    "Xoá các tỉ lệ, cỡ tối thiểu đã học và kiểu chia đã chọn?\nViệc này không hoàn tác được.",
                ),
            ) {
                crate::forget();
            }
        }
        Action::RoleMenu(ref app) | Action::RoleOf(_, ref app) => {
            let app = app.clone();
            // A small tool is left alone by default, whatever its app. / Tiện ích nhỏ mặc định được để yên, bất kể ứng dụng.
            let max_box = match hit.action {
                Action::RoleOf(h, _) => crate::win::has_max_box(h as HWND),
                _ => true,
            };
            let Some(cfg) = with(|w| w.data.as_ref().map(|d| d.cfg.clone())).flatten() else {
                return;
            };
            let current = cfg.roles.get(&app).copied();
            let default = cfg.default_role(&app, max_box);
            let mut items: Vec<(u32, String, bool)> = Role::ALL
                .iter()
                .enumerate()
                .map(|(i, r)| (1 + i as u32, ui::role_name(*r).to_string(), current == Some(*r)))
                .collect();
            items.push((0, String::new(), false));
            items.push((
                9,
                format!("{} ({})", t("Default", "Theo mặc định"), ui::role_name(default)),
                current.is_none(),
            ));
            if let Some((w, h)) = cfg.mins.get(&app) {
                let size = [(*w, t("wide", "ngang")), (*h, t("high", "cao"))]
                    .iter()
                    .filter(|x| x.0 > 0)
                    .map(|x| format!("{} {}", x.1, x.0))
                    .collect::<Vec<_>>()
                    .join(", ");
                items.push((0, String::new(), false));
                items.push((
                    10,
                    format!("{} ({size})", t("Forget the learned minimum size", "Quên cỡ tối thiểu đã học")),
                    false,
                ));
            }
            match menu_at(hwnd, &hit, &items) {
                10 => crate::edit_config(
                    |c| {
                        c.mins.remove(&app);
                    },
                    true,
                ),
                9 => crate::set_role(&app, None),
                n @ 1..=4 => crate::set_role(&app, Some(Role::ALL[n as usize - 1])),
                _ => return,
            }
        }
        Action::ClearRole(app) => crate::set_role(&app, None),
        Action::OpenFolder => crate::open_config_folder(),
        Action::BringBack => crate::run(Command::BringBack),
        Action::Spread => {
            crate::edit_config(|c| c.spread = !c.spread, false);
            say(t(
                "Applies the next time you arrange every monitor.",
                "Có tác dụng ở lần Sắp xếp mọi màn hình kế tiếp.",
            ));
        }
        // Handled by the mouse directly. / Chuột xử lý trực tiếp.
        Action::Scroll => {}
        Action::RescuePct(n) => crate::edit_config(|c| c.rescue_pct = n, false),
        Action::RescueNew => crate::edit_config(|c| c.rescue_new = !c.rescue_new, false),
    }
    refresh();
}

/// Waiting for a new shortcut. / Đang chờ phím tắt mới.
pub fn capturing() -> bool {
    with(|w| w.st.capture.is_some()) == Some(true)
}

/// Stop waiting for a new shortcut. / Thôi chờ phím tắt mới.
fn end_capture() {
    if with(|w| w.st.capture.take()).flatten().is_some() {
        crate::pause_keys(false);
        refresh();
    }
}

fn apply_key(cmd: Command, key: Option<Hotkey>) {
    crate::pause_keys(true);
    let result = crate::set_key(cmd, key);
    crate::resume_keys();
    if let Err(why) = result {
        say(&why);
    }
    refresh();
}

/// A key pressed while waiting for a new shortcut. Returns false when the window is not waiting.
/// Một phím được bấm trong lúc chờ phím tắt mới. Trả về false khi cửa sổ không chờ.
fn captured(vk: u16) -> bool {
    let Some(cmd) = with(|w| w.st.capture).flatten() else {
        return false;
    };
    // The modifiers alone: wait for the key. / Mới có phím bổ trợ: chờ phím chính.
    if matches!(vk, VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN) {
        return true;
    }
    let down = |k: u16| unsafe { GetKeyState(k as i32) < 0 };
    let mut mods = 0;
    for (on, m) in [
        (down(VK_CONTROL), MOD_CONTROL),
        (down(VK_MENU), MOD_ALT),
        (down(VK_SHIFT), MOD_SHIFT),
        (down(VK_LWIN) || down(VK_RWIN), MOD_WIN),
    ] {
        if on {
            mods |= m;
        }
    }
    if mods == 0 && vk == VK_ESCAPE {
        end_capture();
        return true;
    }
    if mods == 0 && matches!(vk, VK_DELETE | VK_BACK) {
        with(|w| w.st.capture = None);
        apply_key(cmd, None);
        return true;
    }
    let key = Hotkey { mods, vk };
    if !key.usable() {
        say(t(
            "Use Win and a key, or two of Ctrl, Alt, Shift and a key.",
            "Cần Win kèm một phím, hoặc hai trong Ctrl, Alt, Shift kèm một phím.",
        ));
        return true;
    }
    with(|w| w.st.capture = None);
    apply_key(cmd, Some(key));
    true
}

unsafe fn handle(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint_window(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let at = point(lparam);
            let changed = with(|w| {
                let before = hit_at(w, w.st.mouse);
                w.st.mouse = at;
                if wparam & 1 == 0 {
                    // The button was released elsewhere (another window took the mouse).
                    // Nút chuột đã được thả ở nơi khác (cửa sổ khác giành mất chuột).
                    w.drag = None;
                    w.st.pressed = None;
                }
                let track = !w.tracking;
                w.tracking = true;
                let mut changed = before != hit_at(w, at);
                if let (Some(grab), Some(bar)) = (w.drag, w.bar) {
                    w.st.scroll = bar.scroll_at(at.1 as f32 - grab, w.max_scroll);
                    changed = true;
                }
                (changed, track)
            });
            if let Some((changed, track)) = changed {
                if track {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                }
                if changed {
                    invalidate(hwnd);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            with(|w| {
                w.st.mouse = (-1, -1);
                w.tracking = false;
            });
            invalidate(hwnd);
            0
        }
        WM_LBUTTONDOWN => {
            let at = point(lparam);
            // Only when already in front: a click sent by another program must not raise the window.
            // Chỉ khi cửa sổ đã ở trước: cú bấm do chương trình khác gửi tới không được kéo cửa sổ lên.
            if GetForegroundWindow() == hwnd {
                SetFocus(hwnd);
            }
            SetCapture(hwnd);
            with(|w| {
                w.st.mouse = at;
                w.st.pressed = hit_at(w, at).map(|i| w.hits[i].action.clone());
                w.st.focus = None;
                if let (Some(Action::Scroll), Some(bar)) = (&w.st.pressed, w.bar) {
                    // Grab the thumb where it was pressed; a press on the track brings it there first.
                    // Nắm con trượt ngay chỗ bấm; bấm vào rãnh thì con trượt nhảy tới đó trước.
                    let y = at.1 as f32;
                    let on_thumb = y >= bar.thumb && y < bar.thumb + bar.len;
                    let grab = if on_thumb { y - bar.thumb } else { bar.len / 2.0 };
                    w.drag = Some(grab);
                    w.st.scroll = bar.scroll_at(y - grab, w.max_scroll);
                }
            });
            invalidate(hwnd);
            0
        }
        WM_LBUTTONUP => {
            let at = point(lparam);
            ReleaseCapture();
            let clicked = with(|w| {
                w.st.mouse = at;
                w.drag = None;
                // Compared by what it does, not by position: the page may have been redrawn meanwhile.
                // So theo việc cần làm, không theo vị trí: trang có thể vừa được vẽ lại.
                let hit = hit_at(w, at).map(|i| w.hits[i].clone());
                match (w.st.pressed.take(), hit) {
                    (Some(a), Some(h)) if a == h.action => Some(h),
                    _ => None,
                }
            })
            .flatten();
            invalidate(hwnd);
            if let Some(hit) = clicked {
                act(hwnd, hit);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let step = ((wparam >> 16) & 0xFFFF) as i16 as f32 / 120.0;
            with(|w| w.st.scroll = (w.st.scroll - step * 56.0).clamp(0.0, w.max_scroll));
            invalidate(hwnd);
            0
        }
        WM_SYSKEYDOWN if captured(wparam as u16) => 0,
        // No menu bar here: Alt alone must not freeze the window, nor Alt with a letter beep.
        // Cửa sổ không có thanh menu: Alt đứng riêng không được làm cửa sổ khựng, Alt kèm chữ không kêu bíp.
        WM_SYSKEYUP if wparam as u16 == VK_MENU => 0,
        WM_SYSCHAR if wparam != 0x20 => 0,
        WM_KEYDOWN => {
            if captured(wparam as u16) {
                return 0;
            }
            match wparam as u16 {
                VK_TAB => {
                    let back = GetKeyState(VK_SHIFT as i32) < 0;
                    with(|w| move_focus(w, back));
                    invalidate(hwnd);
                }
                key @ (VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_HOME | VK_END) => {
                    with(|w| {
                        let to = match key {
                            VK_UP => w.st.scroll - ui::APP_ROW,
                            VK_DOWN => w.st.scroll + ui::APP_ROW,
                            VK_PRIOR => w.st.scroll - ui::LIST_H + ui::APP_ROW,
                            VK_NEXT => w.st.scroll + ui::LIST_H - ui::APP_ROW,
                            VK_HOME => 0.0,
                            _ => w.max_scroll,
                        };
                        w.st.scroll = to.clamp(0.0, w.max_scroll);
                    });
                    invalidate(hwnd);
                }
                // Not while held down: the key may still be the one just chosen as a shortcut.
                // Không tính lúc đang giữ phím: đó có thể là phím vừa được chọn làm phím tắt.
                VK_SPACE | VK_RETURN if lparam & (1 << 30) == 0 => {
                    let hit = with(|w| {
                        let focus = w.st.focus.as_ref()?;
                        w.hits.iter().find(|h| h.action == *focus).cloned()
                    })
                    .flatten();
                    if let Some(hit) = hit {
                        act(hwnd, hit);
                    }
                }
                VK_ESCAPE => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_DPICHANGED => {
            let dpi = (wparam & 0xFFFF) as u32;
            let r = &*(lparam as *const RECT);
            let dpi = dpi.max(96);
            let scale = fit_scale(dpi, work_size(hwnd));
            let (cx, cy) = window_size(dpi, scale);
            let old = with(|w| {
                w.scale = scale;
                w.fonts = Fonts::new(w.scale);
                (w.icons, w.scale)
            });
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                cx,
                cy,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            if let Some((icons, scale)) = old {
                let new = set_icons(hwnd, scale);
                with(|w| w.icons = new);
                for i in icons {
                    DestroyIcon(i);
                }
            }
            invalidate(hwnd);
            0
        }
        WM_TIMER => {
            let state = with(|w| {
                let over = w.toast_end.is_some_and(|end| Instant::now() >= end);
                if over {
                    w.toast_end = None;
                    w.st.toast = None;
                }
                (w.st.page != Page::About, over)
            });
            match state {
                Some((true, _)) => refresh(),
                Some((false, true)) => invalidate(hwnd),
                _ => {}
            }
            0
        }
        WM_SETTINGCHANGE => {
            // The user switched Windows between light and dark. / Người dùng đổi giao diện sáng/tối.
            let dark = dark_mode();
            let changed = with(|w| {
                let changed = w.dark != dark;
                w.dark = dark;
                changed
            });
            if changed == Some(true) {
                apply_frame(hwnd, dark);
                invalidate(hwnd);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ACTIVATE => {
            if wparam & 0xFFFF == 0 {
                end_capture();
            }
            refresh();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_REFRESH);
            end_capture();
            if let Some(w) = WINDOW.with(|o| o.try_borrow_mut().ok().and_then(|mut m| m.take())) {
                for i in w.icons {
                    DestroyIcon(i);
                }
            }
            if QUIT_ON_CLOSE.load(Ordering::Relaxed) {
                PostQuitMessage(0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // A bug in the interface must not bring the arranger down. / Lỗi trong giao diện không được làm sập bộ xếp.
    match catch_unwind(AssertUnwindSafe(|| handle(hwnd, msg, wparam, lparam))) {
        Ok(result) => result,
        Err(_) => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Close the settings window if it is open (when the program exits).
/// Đóng cửa sổ cài đặt nếu đang mở (khi chương trình thoát).
pub fn close() {
    if let Some(hwnd) = with(|w| w.hwnd) {
        unsafe {
            DestroyWindow(hwnd);
        }
    }
}

/// Render every page with sample data to BMP files in `folder`: light and dark, Vietnamese and
/// English, plus the Overview with auto mode off and no window.
/// Vẽ mọi trang với dữ liệu mẫu ra tệp BMP trong `folder`: sáng và tối, tiếng Việt và tiếng Anh,
/// thêm trang Tổng quan khi tắt tự động và chưa có cửa sổ nào.
pub fn capture(folder: &str, scale: f32) -> std::io::Result<usize> {
    start_gdiplus();
    std::fs::create_dir_all(folder)?;
    let fonts = Fonts::new(scale);
    let mut files = 0;
    let mut draw = |d: &UiData, st: &ViewState, dark: bool, name: String| -> std::io::Result<()> {
        let surface = Surface::new((W * scale).round() as i32, (H * scale).round() as i32)
            .ok_or_else(|| std::io::Error::other("no surface"))?;
        {
            let p = Painter::new(&surface, scale, palette(dark), &fonts);
            ui::paint(&p, d, st);
        }
        std::fs::write(std::path::Path::new(folder).join(name), surface.to_bmp())?;
        files += 1;
        Ok(())
    };
    let sample = UiData::sample();
    for vi in [true, false] {
        crate::lang::force(vi);
        let lang = if vi { "vi" } else { "en" };
        for dark in [false, true] {
            let theme = if dark { "dark" } else { "light" };
            for page in Page::ALL {
                draw(&sample, &ViewState::new(page), dark, format!("settings_{}_{theme}_{lang}.bmp", page.code()))?;
            }
            let mut off = sample.clone();
            off.cfg.auto = false;
            off.autostart = false;
            off.preview = off.preview.map(|p| ui::Preview::empty(p.area, 1));
            off.open.clear();
            off.last_app = None;
            draw(&off, &ViewState::new(Page::Overview), dark, format!("settings_overview_off_{theme}_{lang}.bmp"))?;
            let st = ViewState {
                skipped: true,
                ..ViewState::new(Page::Apps)
            };
            draw(&sample, &st, dark, format!("settings_skipped_{theme}_{lang}.bmp"))?;
            let st = ViewState {
                capture: Some(Command::Hold),
                ..ViewState::new(Page::Keys)
            };
            draw(&sample, &st, dark, format!("settings_keys_press_{theme}_{lang}.bmp"))?;
        }
    }
    for dark in [false, true] {
        let theme = if dark { "dark" } else { "light" };
        let texts = [
            ("short", "Không có gì để hoàn tác", false),
            ("role", "Đứng đầu nhóm vai trò \"Cột phụ\". Muốn ô lớn hơn thì đổi vai trò.", false),
            ("long", "Phím tắt đã bị chương trình khác dùng: Win+Alt+A, Win+Alt+S, Win+Alt+Z. Đổi phím ở Cài đặt, trang Phím tắt.", true),
        ];
        for (name, text, warning) in texts {
            let image = crate::osd::image(text, warning, scale, dark)
                .ok_or_else(|| std::io::Error::other("no surface"))?;
            std::fs::write(std::path::Path::new(folder).join(format!("message_{name}_{theme}.bmp")), image.to_bmp())?;
            files += 1;
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_fits_small_screens() {
        // 1366x768 at 125%, 1920x1080 at 175%: smaller than the monitor's scale, whole window visible.
        // 1366x768 ở 125%, 1920x1080 ở 175%: nhỏ hơn tỉ lệ màn hình, thấy trọn cửa sổ.
        for (dpi, work) in [(120, (1366, 708)), (168, (1920, 996))] {
            let s = fit_scale(dpi, work);
            let (w, h) = window_size(dpi, s);
            assert!(s < dpi as f32 / 96.0 && w <= work.0 && h <= work.1, "{dpi} {s} {w}x{h}");
        }
        assert_eq!(fit_scale(144, (3840, 2088)), 1.5);
        assert_eq!(fit_scale(96, (1920, 1040)), 1.0);
    }
}
