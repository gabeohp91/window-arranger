//! Virtual desktops of Windows (Desktop 1, 2, 3… in Task View). Each desktop keeps its own layout;
//! windows on the other desktops are never moved.
//! Uses the documented `IVirtualDesktopManager` COM interface to tell which desktop a window is on,
//! and reads the desktop list and names Explorer keeps in the registry (display only).
//! Desktop ảo của Windows (Desktop 1, 2, 3… trong Task View). Mỗi desktop giữ bố cục riêng; cửa sổ ở
//! desktop khác không bao giờ bị di chuyển.
//! Dùng giao diện COM công khai `IVirtualDesktopManager` để biết cửa sổ thuộc desktop nào, và đọc
//! danh sách, tên desktop mà Explorer lưu trong registry (chỉ để hiển thị).

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::{null, null_mut};

use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RRF_RT_REG_SZ};

use crate::wide;

const CLSID_MANAGER: GUID = GUID::from_u128(0xaa509086_5ca9_4c25_8f95_589d3c07b48a);
const IID_MANAGER: GUID = GUID::from_u128(0xa5cd92ff_29be_454c_8d04_d82879fb3f1b);
const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops";

/// Method table of `IVirtualDesktopManager` (IUnknown first). / Bảng phương thức của `IVirtualDesktopManager`.
#[repr(C)]
struct Vtbl {
    _query_interface: usize,
    _add_ref: usize,
    _release: usize,
    is_on_current: unsafe extern "system" fn(*mut c_void, HWND, *mut i32) -> HRESULT,
    desktop_id: unsafe extern "system" fn(*mut c_void, HWND, *mut GUID) -> HRESULT,
    _move_to_desktop: usize,
}

thread_local! {
    /// The manager object; used only on the UI thread. / Đối tượng quản lý; chỉ dùng trên luồng giao diện.
    static MANAGER: Cell<*mut c_void> = const { Cell::new(null_mut()) };
}

/// Start COM and get the desktop manager. Without it every window counts as on the current desktop.
/// Khởi động COM và lấy bộ quản lý desktop. Không có thì mọi cửa sổ coi như ở desktop hiện tại.
pub fn init() -> bool {
    unsafe {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as _);
        let mut p: *mut c_void = null_mut();
        let code = CoCreateInstance(&CLSID_MANAGER, null_mut(), CLSCTX_ALL, &IID_MANAGER, &mut p);
        if code >= 0 && !p.is_null() {
            MANAGER.with(|m| m.set(p));
            return true;
        }
    }
    false
}

fn manager() -> Option<(*mut c_void, &'static Vtbl)> {
    let p = MANAGER.with(|m| m.get());
    if p.is_null() {
        return None;
    }
    // The first field of a COM object points to its method table. / Trường đầu của đối tượng COM trỏ tới bảng phương thức.
    let vtbl = unsafe { &**(p as *const *const Vtbl) };
    Some((p, vtbl))
}

/// GUID as one number, in the byte order Explorer writes to the registry.
/// GUID dưới dạng một số, theo thứ tự byte Explorer ghi vào registry.
pub fn key(g: &GUID) -> u128 {
    let mut b = [0u8; 16];
    b[..4].copy_from_slice(&g.data1.to_le_bytes());
    b[4..6].copy_from_slice(&g.data2.to_le_bytes());
    b[6..8].copy_from_slice(&g.data3.to_le_bytes());
    b[8..].copy_from_slice(&g.data4);
    u128::from_le_bytes(b)
}

/// `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}` as in the registry. / Dạng chữ như trong registry.
pub fn text(id: u128) -> String {
    let b = id.to_le_bytes();
    let d1 = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let d2 = u16::from_le_bytes([b[4], b[5]]);
    let d3 = u16::from_le_bytes([b[6], b[7]]);
    let tail: String = b[10..].iter().map(|x| format!("{x:02X}")).collect();
    format!("{{{d1:08X}-{d2:04X}-{d3:04X}-{:02X}{:02X}-{tail}}}", b[8], b[9])
}

/// Desktop of a window, 0 when unknown. / Desktop của một cửa sổ, 0 khi không rõ.
pub fn desktop_of(h: HWND) -> u128 {
    let Some((p, v)) = manager() else {
        return 0;
    };
    let mut g: GUID = GUID::from_u128(0);
    let code = unsafe { (v.desktop_id)(p, h, &mut g) };
    if code >= 0 {
        key(&g)
    } else {
        0
    }
}

/// The window is on another virtual desktop (not just hidden). / Cửa sổ đang ở desktop ảo khác (không chỉ bị ẩn).
pub fn elsewhere(h: HWND) -> bool {
    let Some((p, v)) = manager() else {
        return false;
    };
    let mut on: i32 = 1;
    let code = unsafe { (v.is_on_current)(p, h, &mut on) };
    code >= 0 && on == 0
}

fn binary(name: &str) -> Vec<u8> {
    let (key, name) = (wide(KEY), wide(name));
    let mut buf = vec![0u8; 16 * 64];
    let mut size = buf.len() as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if code != 0 {
        return Vec::new();
    }
    buf.truncate(size as usize);
    buf
}

fn ids(bytes: &[u8]) -> Vec<u128> {
    bytes.as_chunks::<16>().0.iter().map(|c| u128::from_le_bytes(*c)).collect()
}

/// Desktops in Task View order. / Các desktop theo thứ tự trong Task View.
pub fn list() -> Vec<u128> {
    ids(&binary("VirtualDesktopIDs"))
}

/// The desktop on screen as Explorer last wrote it. / Desktop đang hiện, theo lần ghi gần nhất của Explorer.
pub fn current_from_registry() -> Option<u128> {
    ids(&binary("CurrentVirtualDesktop")).first().copied().filter(|x| *x != 0)
}

/// Name the user gave a desktop, or "Desktop N". / Tên người dùng đặt cho desktop, hoặc "Desktop N".
pub fn name(id: u128, index: usize) -> String {
    let (key, value) = (wide(&format!("{KEY}\\Desktops\\{}", text(id))), wide("Name"));
    let mut buf = [0u16; 256];
    let mut size = (buf.len() * 2) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let len = buf.iter().position(|c| *c == 0).unwrap_or(0);
    if code == 0 && len > 0 {
        String::from_utf16_lossy(&buf[..len])
    } else {
        format!("Desktop {}", index + 1)
    }
}

/// The current desktop for display: (position from 1, how many, name). `None` with one desktop.
/// Desktop hiện tại để hiển thị: (số thứ tự từ 1, tổng số, tên). `None` khi chỉ có một desktop.
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub index: usize,
    pub count: usize,
    pub name: String,
}

impl Info {
    /// "Desktop 2/3", or "Work (2/3)" for a desktop the user named.
    /// "Desktop 2/3", hoặc "Công việc (2/3)" với desktop người dùng đã đặt tên.
    pub fn label(&self) -> String {
        if self.name == format!("Desktop {}", self.index) {
            format!("Desktop {}/{}", self.index, self.count)
        } else {
            format!("{} ({}/{})", self.name, self.index, self.count)
        }
    }
}

pub fn info(current: u128) -> Option<Info> {
    let all = list();
    if all.len() < 2 {
        return None;
    }
    let cur = if current != 0 { Some(current) } else { current_from_registry() };
    let index = cur.and_then(|c| all.iter().position(|x| *x == c))?;
    Some(Info {
        index: index + 1,
        count: all.len(),
        name: name(all[index], index),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_text_and_key_match_the_registry_layout() {
        let g = GUID::from_u128(0x002518b9_a146_436c_aa4f_03be144f49db);
        let k = key(&g);
        assert_eq!(text(k), "{002518B9-A146-436C-AA4F-03BE144F49DB}");
        // Registry bytes: data1..3 little-endian, then data4 as is. / Byte trong registry.
        let b = k.to_le_bytes();
        assert_eq!(&b[..4], &[0xb9, 0x18, 0x25, 0x00]);
        assert_eq!(&b[8..10], &[0xaa, 0x4f]);
        assert_eq!(ids(&b), vec![k]);
    }
}
