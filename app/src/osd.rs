//! Short messages on the screen, drawn by the app itself. Windows notifications are not used: many
//! people switch them off, and a key press that has no visible effect must still get an answer.
//! The message never takes the focus and lets clicks through.
//! Lời báo ngắn trên màn hình, do phần mềm tự vẽ. Không dùng thông báo của Windows: nhiều người tắt
//! chúng, mà một phím bấm không có tác dụng gì thấy được vẫn phải có lời đáp. Lời báo không bao giờ
//! giành tiêu điểm và để cú bấm chuột xuyên qua.

use std::cell::RefCell;
use std::mem::zeroed;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, KillTimer, RegisterClassW, SetLayeredWindowAttributes,
    SetTimer, SetWindowPos, ShowWindow, HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_HIDE, WM_ERASEBKGND, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::draw::{colorref, palette, start_gdiplus, Align, Fonts, Painter, Size, Surface, Tone};
use crate::{settings, wide, win};

const CLASS: &str = "WindowArranger_Message";
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: i32 = 2;
const DWMWA_BORDER_COLOR: u32 = 34;

const TEXT_W: f32 = 440.0;
const LINE: f32 = 20.0;
const LINES: usize = 3;
const LEFT: f32 = 34.0;
const RIGHT: f32 = 18.0;
const PAD: f32 = 12.0;
/// Room kept under the message. / Khoảng chừa dưới lời báo.
const BOTTOM: f32 = 40.0;

struct Message {
    hwnd: HWND,
    lines: Vec<String>,
    warning: bool,
    scale: f32,
}

thread_local! {
    static MESSAGE: RefCell<Option<Message>> = const { RefCell::new(None) };
}

/// Break a text into lines that fit; what does not fit in the last line is cut when drawn.
/// Ngắt chữ thành các dòng vừa bề rộng; phần thừa ở dòng cuối bị cắt lúc vẽ.
fn wrap(text: &str, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let full = lines.len() == LINES;
        let last = lines.last_mut().unwrap();
        let next = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
        if last.is_empty() || full || width(&next) <= TEXT_W {
            *last = next;
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

/// Lines and size in logical pixels. / Các dòng và kích thước theo điểm ảnh lô-gic.
fn measure(text: &str, scale: f32, fonts: &Fonts) -> Option<(Vec<String>, f32, f32)> {
    let surface = Surface::new(1, 1)?;
    let p = Painter::new(&surface, scale, palette(false), fonts);
    let lines = wrap(text, |s| p.text_width(s, Size::Button));
    let w = lines.iter().map(|l| p.text_width(l, Size::Button)).fold(0.0, f32::max).min(TEXT_W);
    let h = lines.len() as f32 * LINE + 2.0 * PAD;
    Some((lines, w.ceil() + 2.0 + LEFT + RIGHT, h))
}

fn paint(p: &Painter, w: f32, h: f32, lines: &[String], warning: bool) {
    let c = p.colors;
    p.fill(0.0, 0.0, w, h, 0.0, c.surface);
    let dot = if warning { c.tile(Tone::Amber).1 } else { c.accent };
    p.circle(LEFT / 2.0 + 1.0, PAD + LINE / 2.0, 4.0, dot);
    for (i, line) in lines.iter().enumerate() {
        let y = PAD + i as f32 * LINE;
        p.text_cut(line, LEFT, y, w - LEFT - RIGHT, LINE, Size::Button, c.text, Align::Left);
    }
}

/// How long a message stays, by its length. / Lời báo hiện bao lâu, theo độ dài của nó.
fn stay(text: &str) -> u32 {
    (1500 + 45 * text.chars().count() as u32).clamp(2500, 8000)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            MESSAGE.with(|m| {
                let Ok(m) = m.try_borrow() else { return };
                let Some(m) = m.as_ref() else { return };
                let r = win::client_size(hwnd);
                if let Some(surface) = Surface::new(r.0.max(1), r.1.max(1)) {
                    {
                        let fonts = Fonts::new(m.scale);
                        let p = Painter::new(&surface, m.scale, palette(settings::dark_mode()), &fonts);
                        paint(&p, r.0 as f32 / m.scale, r.1 as f32 / m.scale, &m.lines, m.warning);
                    }
                    BitBlt(hdc, 0, 0, r.0, r.1, surface.hdc, 0, 0, SRCCOPY);
                }
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER => {
            KillTimer(hwnd, 1);
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn create() -> HWND {
    unsafe {
        let module = GetModuleHandleW(null());
        let class = wide(CLASS);
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = module;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let none = null_mut();
        let hwnd = CreateWindowExW(ex, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, none, none, module, null());
        if !hwnd.is_null() {
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            // Windows 11; older versions keep square corners. / Windows 11; bản cũ hơn thì góc vuông.
            let round = DWMWCP_ROUND;
            DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&round as *const i32).cast(), 4);
        }
        hwnd
    }
}

/// Show a message at the bottom of a monitor; a new one replaces the one on screen.
/// Hiện lời báo ở phía dưới một màn hình; lời mới thay lời đang hiện.
pub fn show(text: &str, warning: bool, mon: isize) {
    start_gdiplus();
    let scale = win::scale_of(mon) as f32;
    let Some((lines, w, h)) = measure(text, scale, &Fonts::new(scale)) else {
        return;
    };
    let old = MESSAGE.with(|m| m.borrow().as_ref().map(|m| m.hwnd));
    let hwnd = old.unwrap_or_else(create);
    if hwnd.is_null() {
        return;
    }
    let message = Message { hwnd, lines, warning, scale };
    MESSAGE.with(|m| *m.borrow_mut() = Some(message));
    let work = win::work_area(mon);
    let px = |v: f32| (v * scale).round() as i32;
    let (w, h) = (px(w).min(work.w), px(h));
    unsafe {
        let border = colorref(palette(settings::dark_mode()).border_strong);
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, (&border as *const u32).cast(), 4);
        let (x, y) = (work.x + (work.w - w) / 2, work.y + work.h - h - px(BOTTOM));
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        InvalidateRect(hwnd, null(), 0);
        SetTimer(hwnd, 1, stay(text), None);
    }
}

/// A message as an image, for `--capture-ui`. / Lời báo dạng ảnh, cho `--capture-ui`.
pub fn image(text: &str, warning: bool, scale: f32, dark: bool) -> Option<Surface> {
    let fonts = Fonts::new(scale);
    let (lines, w, h) = measure(text, scale, &fonts)?;
    let surface = Surface::new((w * scale).round() as i32, (h * scale).round() as i32)?;
    paint(&Painter::new(&surface, scale, palette(dark), &fonts), w, h, &lines, warning);
    Some(surface)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_messages_wrap_and_stay_within_the_width() {
        start_gdiplus();
        for scale in [1.0, 1.5, 2.0] {
            let fonts = Fonts::new(scale);
            let (lines, w, _) = measure("Không có gì để hoàn tác", scale, &fonts).unwrap();
            assert!(lines.len() == 1 && w < 260.0, "{w}");
            let long = "Phím tắt đã bị chương trình khác dùng: Win+Alt+A, Win+Alt+S, Win+Alt+Z. Đổi phím ở Cài đặt, trang Phím tắt.";
            let (lines, w, _) = measure(long, scale, &fonts).unwrap();
            assert!(lines.len() == 2 && w <= TEXT_W + LEFT + RIGHT + 2.0, "{lines:?} {w}");
            assert_eq!(lines.join(" "), long);
            // A window title can be any length. / Tiêu đề cửa sổ có thể dài bất kỳ.
            let (lines, w, h) = measure(&"tên rất dài ".repeat(60), scale, &fonts).unwrap();
            assert!(lines.len() == LINES && w <= TEXT_W + LEFT + RIGHT + 2.0 && h < 90.0);
        }
    }

    #[test]
    fn longer_messages_stay_longer() {
        assert_eq!(stay("ngắn"), 2500);
        assert!(stay(&"x".repeat(80)) > 4500);
        assert_eq!(stay(&"x".repeat(900)), 8000);
    }
}
