//! Tray icon, its right-click menu and its notifications.
//! Biểu tượng ở khay hệ thống, menu chuột phải và thông báo của nó.

use std::mem::{size_of, zeroed};
use std::ptr::null;

use layout::Role;
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_NONE, NIIF_WARNING, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, GetSystemMetrics,
    PostMessageW, SetForegroundWindow, TrackPopupMenu, HICON, HMENU, MF_CHECKED, MF_GRAYED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, SM_CXSMICON, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    WM_APP, WM_NULL,
};

use crate::icon::{make_hicon, render};
use crate::keys::Command;
use crate::lang::t;
use crate::ui::{app_name, role_name};
use crate::wide;

/// Message the tray sends to the hidden window. / Thông điệp khay gửi về cửa sổ ẩn.
pub const WM_TRAY: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;

/// Menu item codes. / Mã các mục trong menu.
pub mod item {
    pub const ARRANGE: u32 = 1;
    pub const ARRANGE_ALL: u32 = 2;
    pub const NEXT: u32 = 3;
    pub const RESET: u32 = 4;
    pub const UNDO: u32 = 5;
    pub const AUTO: u32 = 6;
    pub const BACK: u32 = 7;
    pub const PROMOTE: u32 = 8;
    pub const HOLD: u32 = 9;
    pub const ROLE_MAIN: u32 = 20;
    pub const ROLE_NORMAL: u32 = 21;
    pub const ROLE_SIDE: u32 = 22;
    pub const ROLE_FLOAT: u32 = 23;
    pub const ROLE_DEFAULT: u32 = 24;
    pub const SETTINGS: u32 = 40;
    pub const EXIT: u32 = 99;
}

/// Text shown when the mouse rests on the icon (at most 127 characters).
/// Dòng chữ hiện khi rê chuột lên biểu tượng (tối đa 127 ký tự).
pub fn tip(auto: bool) -> String {
    let state = if auto {
        t("auto: on", "tự động: bật")
    } else {
        t("auto: off", "tự động: tắt")
    };
    format!("{} – {state}", app_name())
}

fn copy_text(dst: &mut [u16], text: &str) {
    let room = dst.len() - 1;
    for (slot, unit) in dst.iter_mut().zip(text.encode_utf16().take(room)) {
        *slot = unit;
    }
}

/// Only handles, so it can be copied: the caller takes a copy and then calls Windows, without
/// holding the shared state while Explorer answers.
/// Chỉ gồm các handle nên sao chép được: nơi gọi lấy một bản rồi mới gọi Windows, không giữ trạng
/// thái chung trong lúc chờ Explorer trả lời.
#[derive(Clone, Copy)]
pub struct Tray {
    hwnd: HWND,
    icon_on: HICON,
    icon_off: HICON,
}

impl Tray {
    pub fn new(hwnd: HWND) -> Tray {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        Tray {
            hwnd,
            icon_on: make_hicon(&render(size, true)),
            icon_off: make_hicon(&render(size, false)),
        }
    }

    fn data(&self, auto: bool) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = unsafe { zeroed() };
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = self.hwnd;
        d.uID = ICON_ID;
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = WM_TRAY;
        d.hIcon = if auto { self.icon_on } else { self.icon_off };
        copy_text(&mut d.szTip, &tip(auto));
        d
    }

    pub fn add(&self, auto: bool) -> bool {
        unsafe { Shell_NotifyIconW(NIM_ADD, &self.data(auto)) != 0 }
    }

    pub fn update(&self, auto: bool) {
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &self.data(auto));
        }
    }

    /// Small notification next to the tray. / Thông báo nhỏ cạnh khay.
    pub fn balloon(&self, auto: bool, text: &str, warning: bool) {
        let mut d = self.data(auto);
        d.uFlags |= NIF_INFO;
        copy_text(&mut d.szInfo, text);
        copy_text(&mut d.szInfoTitle, app_name());
        d.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_NONE };
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }

    pub fn remove(&self) {
        unsafe {
            let mut d: NOTIFYICONDATAW = zeroed();
            d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            d.hWnd = self.hwnd;
            d.uID = ICON_ID;
            Shell_NotifyIconW(NIM_DELETE, &d);
            DestroyIcon(self.icon_on);
            DestroyIcon(self.icon_off);
        }
    }
}

/// What the menu needs to know. / Những gì menu cần biết.
pub struct MenuInfo {
    /// Shortcut of every command, in `Command::ALL` order. / Phím tắt của từng lệnh, theo thứ tự `Command::ALL`.
    pub keys: [String; 9],
    /// The last used window is left alone; none when there is no such window.
    /// Cửa sổ vừa dùng đang được để yên; không có khi chưa có cửa sổ nào.
    pub held: Option<bool>,
    pub auto: bool,
    /// App of the last used window. / Ứng dụng của cửa sổ vừa dùng.
    pub app: Option<String>,
    pub role: Role,
    pub overridden: bool,
    pub default_role: Role,
}

unsafe fn add(menu: HMENU, code: u32, text: &str, keys: &str, checked: bool) {
    let label = if keys.is_empty() {
        wide(text)
    } else {
        wide(&format!("{text}\t{keys}"))
    };
    let flags = if checked {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    };
    AppendMenuW(menu, flags, code as usize, label.as_ptr());
}

/// Show the menu at the mouse and return the chosen item (0 when dismissed). Only everyday
/// commands live here; the rest is in the settings window.
/// Hiện menu tại vị trí chuột và trả về mục được chọn (0 nếu bấm ra ngoài). Menu chỉ giữ các lệnh
/// dùng hằng ngày; phần còn lại nằm trong cửa sổ cài đặt.
pub fn show_menu(hwnd: HWND, info: &MenuInfo) -> u32 {
    unsafe {
        let menu = CreatePopupMenu();
        let line = || {
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        };
        let command = |code: u32, cmd: Command, text: &str, checked: bool| {
            add(menu, code, text, &info.keys[cmd.code() - 1], checked);
        };
        command(
            item::ARRANGE,
            Command::ArrangeHere,
            t("Arrange current monitor", "Sắp xếp màn hình đang dùng"),
            false,
        );
        command(item::ARRANGE_ALL, Command::ArrangeAll, Command::ArrangeAll.name(), false);
        command(
            item::NEXT,
            Command::NextLayout,
            t("Try another layout", "Đổi sang kiểu chia khác"),
            false,
        );
        command(
            item::RESET,
            Command::Equalize,
            t("Reset this monitor's ratios", "Đặt lại tỉ lệ màn hình này"),
            false,
        );
        command(item::UNDO, Command::Undo, Command::Undo.name(), false);
        command(item::AUTO, Command::ToggleAuto, t("Auto arrange", "Tự động sắp xếp"), info.auto);
        line();
        // About the window used last. / Về cửa sổ vừa dùng.
        command(
            item::BACK,
            Command::BringBack,
            t("Bring the last window to the middle", "Đưa cửa sổ vừa dùng về giữa"),
            false,
        );
        if let Some(held) = info.held {
            command(
                item::PROMOTE,
                Command::Promote,
                t("Move the last window to the first cell", "Đưa cửa sổ vừa dùng lên ô đầu"),
                false,
            );
            command(
                item::HOLD,
                Command::Hold,
                t("Leave the last window alone", "Để yên cửa sổ vừa dùng"),
                held,
            );
        }
        match &info.app {
            Some(app) => {
                let roles = CreatePopupMenu();
                let choices = [
                    (item::ROLE_MAIN, Role::Main),
                    (item::ROLE_NORMAL, Role::Normal),
                    (item::ROLE_SIDE, Role::Side),
                    (item::ROLE_FLOAT, Role::Float),
                ];
                for (code, role) in choices {
                    add(
                        roles,
                        code,
                        role_name(role),
                        "",
                        info.overridden && info.role == role,
                    );
                }
                let default = format!(
                    "{} ({})",
                    t("Default", "Theo mặc định"),
                    role_name(info.default_role)
                );
                add(roles, item::ROLE_DEFAULT, &default, "", !info.overridden);
                let title = wide(&format!(
                    "{}{}",
                    t("Role of ", "Vai trò của "),
                    layout::profiles::display_name(app)
                ));
                AppendMenuW(menu, MF_POPUP | MF_STRING, roles as usize, title.as_ptr());
            }
            None => {
                let title = wide(t(
                    "Window role (no window selected yet)",
                    "Vai trò cửa sổ (chưa chọn cửa sổ nào)",
                ));
                AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, title.as_ptr());
            }
        }
        line();
        add(menu, item::SETTINGS, t("Settings…", "Cài đặt…"), "", false);
        line();
        add(menu, item::EXIT, t("Exit", "Thoát"), "", false);

        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // The owner must be in the foreground for the menu to close on an outside click.
        // Cửa sổ chủ phải ở tiền cảnh thì menu mới tự đóng khi bấm ra ngoài.
        SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            at.x,
            at.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        chosen as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tip_fits_the_tooltip() {
        let _lock = crate::lang::test_lock();
        for vi in [false, true] {
            crate::lang::force(vi);
            for auto in [false, true] {
                assert!(tip(auto).encode_utf16().count() < 128);
            }
        }
        crate::lang::force(true);
        assert_eq!(tip(true), "Sắp xếp cửa sổ – tự động: bật");
        crate::lang::force(false);
        assert_eq!(tip(false), "Window Arranger – auto: off");
    }
}
