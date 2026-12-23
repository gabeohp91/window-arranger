//! Reading and moving the windows of other apps. Nothing is injected into other processes and no
//! window is ever activated.
//! Đọc và di chuyển cửa sổ của các ứng dụng khác. Không chèn gì vào tiến trình khác và không bao
//! giờ kích hoạt cửa sổ nào.

use std::collections::HashMap;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use layout::{profiles, Kind, Rect, Role};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HDC, HMONITOR,
    MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetWindow, GetWindowPlacement, WINDOWPLACEMENT, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetClientRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, SetWindowPos, ShowWindow,
    ShowWindowAsync, GA_ROOT, GWL_EXSTYLE, GWL_STYLE, GW_OWNER, HWND_NOTOPMOST, HWND_TOPMOST, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE, SW_SHOWNOACTIVATE,
};

use crate::config::Config;
use crate::desktops;
use crate::wide;

const WS_CAPTION: isize = 0x00C0_0000;
const WS_THICKFRAME: isize = 0x0004_0000;
const WS_MAXIMIZEBOX: isize = 0x0001_0000;
const WS_EX_TOOLWINDOW: isize = 0x80;
const WS_EX_APPWINDOW: isize = 0x0004_0000;
const WS_EX_NOACTIVATE: isize = 0x0800_0000;
const WS_EX_TOPMOST: isize = 0x8;
const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
const DWMWA_CLOAKED: u32 = 14;
/// Host of UWP apps; the real app is a child window of another process.
/// Khung chứa ứng dụng UWP; ứng dụng thật là một cửa sổ con thuộc tiến trình khác.
const UWP_HOST: &str = "applicationframehost.exe";

/// Test aid (`--only-title <prefix>`): only windows whose title starts with the prefix exist for
/// the arranger, so a test can run without touching the user's windows.
/// Hỗ trợ kiểm thử (`--only-title <tiền tố>`): bộ xếp chỉ thấy các cửa sổ có tiêu đề bắt đầu bằng
/// tiền tố, để bài thử chạy mà không đụng tới cửa sổ của người dùng.
pub static ONLY_TITLE: OnceLock<String> = OnceLock::new();

#[derive(Clone, Debug)]
pub struct WinInfo {
    pub h: isize,
    pub mon: isize,
    pub title: String,
    pub app: String,
    pub role: Role,
    pub kind: Kind,
    /// Minimized, maximized or on another virtual desktop: keeps its slot, is not tiled.
    /// Thu nhỏ, phóng to hoặc ở desktop ảo khác: giữ chỗ, không xếp.
    pub parked: bool,
    /// Visible frame (without the invisible border). / Khung nhìn thấy (bỏ viền trong suốt).
    pub frame: Rect,
    /// Just opened: its position means nothing yet. / Vừa mở: vị trí của nó chưa có ý nghĩa.
    pub fresh: bool,
    /// Virtual desktop, 0 = unknown (minimized and maximized windows are not asked).
    /// Desktop ảo, 0 = không rõ (không hỏi với cửa sổ thu nhỏ, phóng to).
    pub desk: u128,
}

pub fn title(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn class(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn style(h: HWND, extended: bool) -> isize {
    unsafe { GetWindowLongPtrW(h, if extended { GWL_EXSTYLE } else { GWL_STYLE }) }
}

fn pid_of(h: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(h, &mut pid);
    }
    pid
}

fn from_rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

pub fn frame_of(h: HWND) -> Rect {
    let mut r: RECT = unsafe { zeroed() };
    unsafe {
        let code = DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut r as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        );
        if code != 0 {
            GetWindowRect(h, &mut r);
        }
    }
    from_rect(r)
}

pub fn cloaked(h: HWND) -> bool {
    let mut value: i32 = 0;
    let code = unsafe {
        DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut value as *mut i32).cast(), 4)
    };
    code == 0 && value != 0
}

/// Size of the inside of a window. / Kích thước phần trong của một cửa sổ.
pub fn client_size(h: HWND) -> (i32, i32) {
    let mut r: RECT = unsafe { zeroed() };
    unsafe {
        GetClientRect(h, &mut r);
    }
    (r.right, r.bottom)
}

pub fn zoomed(h: HWND) -> bool {
    unsafe { IsZoomed(h) != 0 }
}

pub fn iconic(h: HWND) -> bool {
    unsafe { IsIconic(h) != 0 }
}

/// A "real" app window: visible, not an owned or tool window, resizable, not always-on-top.
/// Cửa sổ ứng dụng "thật": hiện, không phải cửa sổ phụ hay công cụ, đổi được kích thước, không ghim trên cùng.
pub fn eligible(h: HWND) -> bool {
    unsafe {
        if IsWindowVisible(h) == 0 {
            return false;
        }
        if let Some(prefix) = ONLY_TITLE.get() {
            // Test windows are tool windows; the other rules still hold. / Cửa sổ thử là loại công cụ; các luật khác vẫn áp dụng.
            return title(h).starts_with(prefix.as_str()) && resizable(h) && style(h, true) & WS_EX_TOPMOST == 0;
        }
        if !GetWindow(h, GW_OWNER).is_null() {
            return false;
        }
        let (ex, st) = (style(h, true), style(h, false));
        if ex & WS_EX_TOOLWINDOW != 0 && ex & WS_EX_APPWINDOW == 0 {
            return false;
        }
        if ex & (WS_EX_NOACTIVATE | WS_EX_TOPMOST) != 0 {
            return false;
        }
        if st & WS_THICKFRAME == 0 || GetWindowTextLengthW(h) == 0 {
            return false;
        }
        if pid_of(h) == GetCurrentProcessId() {
            return false;
        }
        let c = class(h);
        !(c == "Progman" || c == "WorkerW" || c.starts_with("Shell_"))
    }
}

/// Lower-case executable name of a process, empty when it cannot be read.
/// Tên tệp chạy (viết thường) của một tiến trình, rỗng nếu không đọc được.
fn process_name(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
    }
}

fn app_cached(h: HWND, cache: &mut HashMap<u32, String>) -> String {
    let pid = pid_of(h);
    let mut name = cache
        .entry(pid)
        .or_insert_with(|| process_name(pid))
        .clone();
    if name == UWP_HOST {
        let core = wide("Windows.UI.Core.CoreWindow");
        let child = unsafe { FindWindowExW(h, null_mut(), core.as_ptr(), null()) };
        if !child.is_null() {
            let inner = process_name(pid_of(child));
            if !inner.is_empty() {
                name = inner;
            }
        }
    }
    if name.is_empty() {
        name = "?".to_string();
    }
    name
}

/// App of a window, e.g. `chrome.exe`. / Ứng dụng của một cửa sổ, vd `chrome.exe`.
pub fn app_of(h: HWND) -> String {
    app_cached(h, &mut HashMap::new())
}

pub fn visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h) != 0 }
}

/// A window of this app, the taskbar, the tray or the desktop.
/// Cửa sổ của chính phần mềm này, thanh tác vụ, khay hoặc màn hình nền.
pub fn own_or_shell(h: HWND) -> bool {
    let c = class(h);
    pid_of(h) == unsafe { GetCurrentProcessId() }
        || c == "Progman"
        || c == "WorkerW"
        || c.starts_with("Shell_")
        || c == "NotifyIconOverflowWindow"
        || c == "TopLevelWindowForOverflowXamlIsland"
}

pub fn has_max_box(h: HWND) -> bool {
    style(h, false) & WS_MAXIMIZEBOX != 0
}

/// Every top-level window, topmost first. / Mọi cửa sổ cấp cao, cửa sổ trên cùng trước.
pub fn windows() -> Vec<HWND> {
    top_level()
}

fn top_level() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, list: LPARAM) -> i32 {
        (*(list as *mut Vec<HWND>)).push(h);
        1
    }
    let mut list: Vec<HWND> = Vec::new();
    unsafe {
        EnumWindows(Some(each), &mut list as *mut Vec<HWND> as LPARAM);
    }
    list
}

/// Windows of the current virtual desktop to tile, topmost first. Windows on other virtual desktops
/// are left out: they belong to that desktop's layout. `auto` = also return minimized and maximized
/// windows (marked `parked`) so that they keep their slots.
/// Các cửa sổ cần xếp của desktop ảo hiện tại, cửa sổ trên cùng trước. Cửa sổ ở desktop ảo khác bị
/// bỏ ra: chúng thuộc bố cục của desktop đó. `auto` = lấy cả cửa sổ đang thu nhỏ, phóng to (đánh dấu
/// `parked`) để giữ chỗ của chúng.
pub fn collect(cfg: &Config, auto: bool) -> Vec<WinInfo> {
    let mut cache = HashMap::new();
    let mut list = Vec::new();
    for h in top_level() {
        if !eligible(h) {
            continue;
        }
        let (min, cloak) = (iconic(h), cloaked(h));
        if cloak && desktops::elsewhere(h) {
            continue;
        }
        if !auto && (min || cloak) {
            continue;
        }
        let app = app_cached(h, &mut cache);
        let role = cfg.role_of(&app, has_max_box(h));
        if role == Role::Float {
            continue;
        }
        let parked = min || cloak || zoomed(h);
        list.push(WinInfo {
            h: h as isize,
            mon: monitor_of(h),
            title: title(h),
            kind: profiles::kind(&app),
            app,
            role,
            parked: auto && parked,
            frame: frame_of(h),
            fresh: false,
            desk: if parked { 0 } else { desktops::desktop_of(h) },
        });
    }
    list
}

/// Why a window is not arranged. / Vì sao một cửa sổ không được xếp.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// The user said so for this window. / Người dùng bảo để yên riêng cửa sổ này.
    Held,
    /// Just brought to the middle; auto mode waits for the next arrange.
    /// Vừa được đưa về giữa; chế độ tự động chờ lần sắp xếp kế tiếp.
    Middle,
    /// Its app has the role "leave alone". / Ứng dụng của nó có vai trò "để yên".
    Role,
    /// Small tool or dialog. / Tiện ích nhỏ hoặc hộp thoại.
    Small,
    /// Always on top. / Ghim trên cùng.
    Pinned,
    /// Its size cannot be changed. / Không đổi được cỡ.
    FixedSize,
    /// Maximized: auto mode waits until it is restored. / Đang phóng to: chế độ tự động chờ tới khi nó thu lại.
    Zoomed,
}

#[derive(Clone, Debug)]
pub struct Skipped {
    pub h: isize,
    pub app: String,
    pub title: String,
    pub why: Why,
}

/// Ordinary windows on screen that `collect` leaves out. `mark` = reason known by the arranger.
/// Các cửa sổ bình thường đang hiện mà `collect` bỏ ra. `mark` = lý do do bộ xếp biết.
pub fn skipped(cfg: &Config, mark: impl Fn(isize) -> Option<Why>) -> Vec<Skipped> {
    let mut cache = HashMap::new();
    let mut list = Vec::new();
    for h in top_level() {
        let owned = unsafe { !GetWindow(h, GW_OWNER).is_null() };
        if owned || !rescuable(h) || iconic(h) {
            continue;
        }
        let title = title(h);
        if title.is_empty() {
            continue;
        }
        let app = app_cached(h, &mut cache);
        let why = if let Some(why) = mark(h as isize) {
            why
        } else if !resizable(h) {
            Why::FixedSize
        } else if style(h, true) & WS_EX_TOPMOST != 0 {
            Why::Pinned
        } else if !eligible(h) {
            continue;
        } else if cfg.role_of(&app, has_max_box(h)) != Role::Float {
            if !cfg.auto || !zoomed(h) {
                continue;
            }
            Why::Zoomed
        } else if cfg.roles.contains_key(&app) {
            Why::Role
        } else {
            Why::Small
        };
        list.push(Skipped {
            h: h as isize,
            app,
            title,
            why,
        });
    }
    list
}

/// The desktop on screen: the one most visible windows are on, else what Explorer wrote last.
/// Desktop đang hiện: desktop có nhiều cửa sổ đang hiện nhất, không thì theo lần ghi gần nhất của Explorer.
pub fn current_desktop(wins: &[WinInfo]) -> u128 {
    let mut count: HashMap<u128, usize> = HashMap::new();
    for w in wins.iter().filter(|w| w.desk != 0) {
        *count.entry(w.desk).or_default() += 1;
    }
    count
        .into_iter()
        .max_by_key(|(id, n)| (*n, *id))
        .map(|(id, _)| id)
        .or_else(desktops::current_from_registry)
        .unwrap_or(0)
}

/// A window the user can ask to bring back to the middle: any visible top-level window of another
/// program with a title bar or a resizable frame, except the desktop and the taskbar.
/// Cửa sổ người dùng có thể nhờ đưa về giữa: mọi cửa sổ cấp cao đang hiện của chương trình khác có
/// thanh tiêu đề hoặc khung đổi cỡ được, trừ màn hình nền và thanh tác vụ.
pub fn rescuable(h: HWND) -> bool {
    unsafe {
        if h.is_null() || IsWindowVisible(h) == 0 || GetAncestor(h, GA_ROOT) != h || cloaked(h) {
            return false;
        }
        if let Some(prefix) = ONLY_TITLE.get() {
            return title(h).starts_with(prefix.as_str());
        }
        if pid_of(h) == GetCurrentProcessId() {
            return false;
        }
        let st = style(h, false);
        if st & (WS_CAPTION | WS_THICKFRAME) == 0 {
            return false;
        }
        let ex = style(h, true);
        if ex & WS_EX_TOOLWINDOW != 0 && ex & WS_EX_APPWINDOW == 0 {
            return false;
        }
        let c = class(h);
        !(c == "Progman" || c == "WorkerW" || c.starts_with("Shell_") || c == "NotifyIconOverflowWindow")
    }
}

pub fn resizable(h: HWND) -> bool {
    style(h, false) & WS_THICKFRAME != 0
}

pub fn has_caption(h: HWND) -> bool {
    style(h, false) & WS_CAPTION == WS_CAPTION
}

/// Every monitor. / Mọi màn hình.
pub fn monitors() -> Vec<isize> {
    unsafe extern "system" fn each(m: HMONITOR, _dc: HDC, _r: *mut RECT, list: LPARAM) -> i32 {
        (*(list as *mut Vec<isize>)).push(m as isize);
        1
    }
    let mut list: Vec<isize> = Vec::new();
    unsafe {
        EnumDisplayMonitors(null_mut(), null(), Some(each), &mut list as *mut Vec<isize> as LPARAM);
    }
    list
}

/// Apps that have a window open, topmost first, no repeats (for the Apps page).
/// Các ứng dụng đang có cửa sổ mở, cửa sổ trên cùng trước, không trùng (cho trang Ứng dụng).
pub fn open_apps() -> Vec<String> {
    let mut cache = HashMap::new();
    let mut list: Vec<String> = Vec::new();
    for h in top_level() {
        if eligible(h) && !cloaked(h) {
            let app = app_cached(h, &mut cache);
            if app != "?" && !list.contains(&app) {
                list.push(app);
            }
        }
    }
    list
}

pub fn monitor_of(h: HWND) -> isize {
    unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) as isize }
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

/// Monitor under the mouse. In test mode (`--only-title`) the monitor of the first test window,
/// since the mouse belongs to the user.
/// Màn hình dưới con trỏ chuột. Ở chế độ thử (`--only-title`) là màn hình của cửa sổ thử đầu tiên,
/// vì chuột là của người dùng.
pub fn monitor_at_cursor() -> isize {
    if ONLY_TITLE.get().is_some() {
        if let Some(h) = top_level().into_iter().find(|h| eligible(*h)) {
            return monitor_of(h);
        }
    }
    let (x, y) = cursor();
    unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) as isize }
}

fn monitor_info(mon: isize) -> MONITORINFO {
    let mut info: MONITORINFO = unsafe { zeroed() };
    info.cbSize = size_of::<MONITORINFO>() as u32;
    unsafe {
        GetMonitorInfoW(mon as HMONITOR, &mut info);
    }
    info
}

/// Monitor area without the taskbar. / Vùng màn hình trừ thanh tác vụ.
pub fn work_area(mon: isize) -> Rect {
    from_rect(monitor_info(mon).rcWork)
}

/// The whole monitor. / Toàn bộ màn hình.
pub fn monitor_rect(mon: isize) -> Rect {
    from_rect(monitor_info(mon).rcMonitor)
}

/// The main monitor (the one with the Start button by default). / Màn hình chính.
pub fn is_primary(mon: isize) -> bool {
    monitor_info(mon).dwFlags & 1 != 0
}

/// Monitor scaling, 1.0 = 96 DPI. / Độ phóng của màn hình, 1.0 = 96 DPI.
pub fn scale_of(mon: isize) -> f64 {
    let (mut x, mut y) = (96u32, 96u32);
    let code = unsafe { GetDpiForMonitor(mon as HMONITOR, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    if code == 0 && x >= 48 {
        x as f64 / 96.0
    } else {
        1.0
    }
}

/// A full-screen app (game, video) is in front on this monitor: leave it alone.
/// Đang có ứng dụng toàn màn hình (trò chơi, video) ở trước trên màn hình này: không đụng vào.
pub fn is_fullscreen(mon: isize) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || zoomed(fg) || monitor_of(fg) != mon {
            return false;
        }
        let c = class(fg);
        if c == "Progman" || c == "WorkerW" {
            return false;
        }
        let mut r: RECT = zeroed();
        GetWindowRect(fg, &mut r);
        let m = monitor_info(mon).rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

/// Put the visible frame of a window exactly on `t`, without activating it or changing the
/// stacking order.
/// Đặt khung nhìn thấy của cửa sổ đúng vào `t`, không kích hoạt và không đổi thứ tự chồng.
pub fn move_to(h: HWND, t: Rect) {
    unsafe {
        if zoomed(h) {
            ShowWindow(h, SW_RESTORE);
        }
        set_frame(h, t, true);
    }
}

/// Bring a window back as a normal window (not maximized, not minimized) with its frame on `t`.
/// Nothing waits for the other app and nothing is activated. `resize` = false keeps its size.
/// Đưa cửa sổ về dạng cửa sổ thường (không phóng to, không thu nhỏ) với khung đặt vào `t`. Không chờ
/// ứng dụng kia và không kích hoạt gì. `resize` = false thì giữ nguyên cỡ.
pub fn bring_back(h: HWND, t: Rect, resize: bool) {
    unsafe {
        if zoomed(h) || iconic(h) {
            ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        }
        set_frame(h, t, resize);
    }
}

/// Size a minimized window takes when restored, as its visible frame (the position is not used).
/// Cỡ của cửa sổ đang thu nhỏ khi mở lại, tính theo khung nhìn thấy (không dùng vị trí).
pub fn normal_size(h: HWND) -> Rect {
    unsafe {
        let mut wp: WINDOWPLACEMENT = zeroed();
        wp.length = size_of::<WINDOWPLACEMENT>() as u32;
        if GetWindowPlacement(h, &mut wp) == 0 {
            return Rect::default();
        }
        let r = from_rect(wp.rcNormalPosition);
        // Resizable windows have an unseen border left, right and below. / Cửa sổ đổi cỡ được có viền ẩn ở trái, phải và dưới.
        let edge = if resizable(h) { (7.0 * scale_of(monitor_of(h))).round() as i32 } else { 0 };
        Rect::new(r.x, r.y, (r.w - 2 * edge).max(1), (r.h - edge).max(1))
    }
}

/// Put a window above the others without activating it. Windows keeps a background program from
/// placing a window above the one in use, so it goes through the always-on-top band and back.
/// Đưa cửa sổ lên trên các cửa sổ khác mà không kích hoạt nó. Windows không cho chương trình nền đặt
/// cửa sổ đè lên cửa sổ đang dùng, nên phải đi qua lớp "luôn ở trên" rồi trở lại.
pub fn raise(h: HWND) {
    let topmost = style(h, true) & WS_EX_TOPMOST != 0;
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe {
        SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, flags);
        if !topmost {
            SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
        }
    }
}

fn set_frame(h: HWND, t: Rect, resize: bool) {
    unsafe {
        let mut wr: RECT = zeroed();
        GetWindowRect(h, &mut wr);
        let f = frame_of(h);
        // Windows 10/11 windows have an invisible border: compensate so the gaps are even.
        // Cửa sổ Windows 10/11 có viền trong suốt: bù lại để khoảng cách giữa các ô đều nhau.
        let fix = |v: i32| if (0..=40).contains(&v) { v } else { 0 };
        let (l, tp) = (fix(f.x - wr.left), fix(f.y - wr.top));
        let (r, b) = (fix(wr.right - f.right()), fix(wr.bottom - f.bottom()));
        // ASYNCWINDOWPOS: do not hang when the other app is slow. / không treo nếu ứng dụng kia chậm.
        SetWindowPos(
            h,
            null_mut(),
            t.x - l,
            t.y - tp,
            t.w + l + r,
            t.h + tp + b,
            SWP_NOZORDER
                | SWP_NOACTIVATE
                | SWP_NOOWNERZORDER
                | SWP_ASYNCWINDOWPOS
                | if resize { 0 } else { SWP_NOSIZE },
        );
    }
}
