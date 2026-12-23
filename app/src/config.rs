//! Settings: stored in `%APPDATA%\SapXepCuaSo\config.ini`. The first run imports what version 1.0
//! kept in the registry (`HKCU\Software\SapXepCuaSo`).
//! Cài đặt: lưu ở `%APPDATA%\SapXepCuaSo\config.ini`. Lần chạy đầu lấy lại những gì bản 1.0 đã lưu
//! trong registry (`HKCU\Software\SapXepCuaSo`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use layout::{profiles, Kind, Options, Role, Weights};

use crate::keys::{Command, Hotkey};
use crate::lang::Lang;

/// How the cells are chosen: one choice for the user, two switches for the engine.
/// Cách chia ô: một lựa chọn cho người dùng, hai công tắc cho bộ máy.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// Layout and cell sizes follow the open apps. / Kiểu chia và cỡ ô theo các ứng dụng đang mở.
    ByApp,
    /// Layout follows the apps, cells of equal size. / Kiểu chia theo ứng dụng, các ô bằng nhau.
    Even,
    /// Always the same layout for a number of windows. / Mỗi số cửa sổ luôn một kiểu chia.
    Fixed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Re-tile a monitor whenever its set of windows changes.
    /// Xếp lại một màn hình mỗi khi tập cửa sổ trên đó thay đổi.
    pub auto: bool,
    pub gap: i32,
    pub language: Lang,
    pub smart_shape: bool,
    pub smart_ratio: bool,
    pub keep_position: bool,
    /// Leave small tools and dialog-like windows alone.
    /// Để yên các tiện ích nhỏ và cửa sổ kiểu hộp thoại.
    pub skip_small: bool,
    /// 0 = automatic. / 0 = tự động.
    pub max_tiles: usize,
    /// Arranging every monitor moves windows that would share a cell to a monitor with room.
    /// Khi sắp xếp mọi màn hình, cửa sổ phải dùng chung ô được chuyển sang màn hình còn chỗ.
    pub spread: bool,
    /// A window brought back to the middle takes this percentage of the screen area (25..=90).
    /// 75 % of the area = each side about 87 %; 44 % = each side 2/3, like a 1.5x crop.
    /// Cửa sổ được đưa về giữa chiếm chừng này phần trăm diện tích màn hình (25..=90).
    /// 75 % diện tích = mỗi cạnh khoảng 87 %; 44 % = mỗi cạnh 2/3, như crop 1,5x.
    pub rescue_pct: u8,
    /// Bring back by itself a new window that opens bigger than the screen or outside it.
    /// Tự đưa về cửa sổ mới mở to hơn màn hình hoặc nằm ngoài màn hình.
    pub rescue_new: bool,
    /// Roles chosen by the user, by executable name. / Vai trò người dùng chọn, theo tên tệp chạy.
    pub roles: BTreeMap<String, Role>,
    /// Learned divider ratios. / Tỉ lệ đường chia đã học.
    pub weights: Weights,
    /// Learned minimum window sizes at 96 DPI. / Kích thước cửa sổ tối thiểu đã học, ở 96 DPI.
    pub mins: BTreeMap<String, (i32, i32)>,
    /// Shape the user picked for a window count. / Kiểu chia người dùng đã chọn cho một số cửa sổ.
    pub shapes: BTreeMap<String, String>,
    /// Shortcuts the user changed, by command name; `None` = switched off.
    /// Phím tắt người dùng đã đổi, theo tên lệnh; `None` = đã tắt.
    pub keys: BTreeMap<String, Option<Hotkey>>,
    /// Changed since the last save (not written to the file). / Đã đổi từ lần lưu trước (không ghi vào tệp).
    pub dirty: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            auto: true,
            gap: 8,
            language: Lang::Auto,
            smart_shape: true,
            smart_ratio: true,
            keep_position: true,
            skip_small: true,
            max_tiles: 0,
            spread: true,
            rescue_pct: 75,
            rescue_new: true,
            roles: BTreeMap::new(),
            weights: Weights::new(),
            mins: BTreeMap::new(),
            shapes: BTreeMap::new(),
            keys: BTreeMap::new(),
            dirty: false,
        }
    }
}

impl Config {
    /// Role used when the user has not picked one. `max_box` = the window has a maximize button;
    /// an unknown app without one is treated as a dialog.
    /// Vai trò dùng khi người dùng chưa chọn. `max_box` = cửa sổ có nút phóng to; ứng dụng lạ không
    /// có nút này được coi là hộp thoại.
    pub fn default_role(&self, app: &str, max_box: bool) -> Role {
        let role = profiles::default_role(app);
        if !self.skip_small {
            return if role == Role::Float {
                Role::Normal
            } else {
                role
            };
        }
        if profiles::kind(app) == Kind::Other && !max_box {
            return Role::Float;
        }
        role
    }

    pub fn role_of(&self, app: &str, max_box: bool) -> Role {
        match self.roles.get(app) {
            Some(r) => *r,
            None => self.default_role(app, max_box),
        }
    }

    pub fn options(&self, scale: f64) -> Options {
        Options {
            gap: self.gap,
            scale,
            smart_shape: self.smart_shape,
            smart_ratio: self.smart_ratio,
            keep_position: self.keep_position,
            respect_min: true,
            max_tiles: self.max_tiles,
        }
    }

    pub fn style(&self) -> Style {
        match (self.smart_shape, self.smart_ratio) {
            (true, true) => Style::ByApp,
            (true, false) => Style::Even,
            _ => Style::Fixed,
        }
    }

    pub fn set_style(&mut self, s: Style) {
        self.smart_shape = s != Style::Fixed;
        self.smart_ratio = s == Style::ByApp;
    }

    /// Share of the screen for a window brought back. / Phần màn hình dành cho cửa sổ được đưa về.
    pub fn rescue_share(&self) -> f64 {
        self.rescue_pct.clamp(25, 90) as f64 / 100.0
    }

    /// Forget ratios, minimum sizes and chosen shapes. / Quên tỉ lệ, kích thước tối thiểu và kiểu chia đã chọn.
    pub fn forget(&mut self) {
        self.weights.clear();
        self.mins.clear();
        self.shapes.clear();
        self.dirty = true;
    }
}

/// A name that can be written on one line of the file. / Tên ghi được trên một dòng của tệp.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 200 && !name.contains(['|', '\n', '\r'])
}

/// Read the file text. Unknown or broken lines keep the default.
/// Đọc nội dung tệp. Dòng lạ hoặc hỏng thì giữ giá trị mặc định.
pub fn parse(text: &str) -> Config {
    let mut c = Config::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let on = value == "1";
        match key {
            "auto" => c.auto = on,
            "gap" => c.gap = value.parse::<i32>().unwrap_or(8).clamp(0, 64),
            "language" => c.language = Lang::parse(value),
            "smart_shape" => c.smart_shape = on,
            "smart_ratio" => c.smart_ratio = on,
            "keep_position" => c.keep_position = on,
            "skip_small" => c.skip_small = on,
            "max_tiles" => c.max_tiles = value.parse::<usize>().unwrap_or(0).min(99),
            "spread" => c.spread = on,
            "rescue_pct" => c.rescue_pct = value.parse::<u8>().unwrap_or(75).clamp(25, 90),
            "rescue_new" => c.rescue_new = on,
            "role" => {
                // role=<exe>|<main/normal/side/float>
                if let Some((app, role)) = value.rsplit_once('|') {
                    let app = app.trim().to_lowercase();
                    if let (true, Some(role)) = (valid_name(&app), Role::parse(role)) {
                        c.roles.insert(app, role);
                    }
                }
            }
            "weight" => {
                // weight=<node key>=<r1,r2,...>
                if let Some((node, list)) = value.rsplit_once('=') {
                    let v: Vec<f64> = list
                        .split(',')
                        .filter_map(|x| x.trim().parse::<f64>().ok())
                        .collect();
                    let ok = v.len() >= 2
                        && v.len() == list.split(',').count()
                        && v.iter().all(|x| x.is_finite() && *x > 0.0);
                    if ok && !node.trim().is_empty() {
                        c.weights.insert(node.trim().to_string(), v);
                    }
                }
            }
            "min" => {
                // min=<exe>|<width>|<height>
                let mut parts = value.rsplitn(3, '|');
                let (h, w, app) = (parts.next(), parts.next(), parts.next());
                if let (Some(app), Some(Ok(w)), Some(Ok(h))) =
                    (app, w.map(str::parse::<i32>), h.map(str::parse::<i32>))
                {
                    let app = app.trim().to_lowercase();
                    if valid_name(&app) && (0..=20000).contains(&w) && (0..=20000).contains(&h) {
                        c.mins.insert(app, (w, h));
                    }
                }
            }
            "shape" => {
                // shape=<sig>|<shape id>
                if let Some((sig, id)) = value.split_once('|') {
                    if !sig.trim().is_empty() && !id.trim().is_empty() {
                        c.shapes.insert(sig.trim().to_string(), id.trim().to_string());
                    }
                }
            }
            "key" => {
                // key=<command>|<combination, empty = off>
                if let Some((id, combo)) = value.split_once('|') {
                    let (id, combo) = (id.trim(), combo.trim());
                    let key = Hotkey::parse(combo);
                    if Command::ALL.iter().any(|x| x.1 == id) && (combo.is_empty() || key.is_some()) {
                        c.keys.insert(id.to_string(), key);
                    }
                }
            }
            _ => {}
        }
    }
    c
}

pub fn to_text(c: &Config) -> String {
    let n = |b: bool| if b { 1 } else { 0 };
    let mut s = format!(
        "auto={}\ngap={}\nlanguage={}\nsmart_shape={}\nsmart_ratio={}\nkeep_position={}\nskip_small={}\nmax_tiles={}\nspread={}\nrescue_pct={}\nrescue_new={}\n",
        n(c.auto),
        c.gap,
        c.language.code(),
        n(c.smart_shape),
        n(c.smart_ratio),
        n(c.keep_position),
        n(c.skip_small),
        c.max_tiles,
        n(c.spread),
        c.rescue_pct,
        n(c.rescue_new),
    );
    for (app, role) in &c.roles {
        s.push_str(&format!("role={app}|{}\n", role.code()));
    }
    for (node, v) in &c.weights {
        let list: Vec<String> = v.iter().map(|x| format!("{x:.4}")).collect();
        s.push_str(&format!("weight={node}={}\n", list.join(",")));
    }
    for (app, (w, h)) in &c.mins {
        s.push_str(&format!("min={app}|{w}|{h}\n"));
    }
    for (sig, id) in &c.shapes {
        s.push_str(&format!("shape={sig}|{id}\n"));
    }
    for (id, key) in &c.keys {
        s.push_str(&format!("key={id}|{}\n", key.map(|k| k.to_string()).unwrap_or_default()));
    }
    s
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("SapXepCuaSo").join("config.ini"))
}

/// Path of the settings file, for display. / Đường dẫn tệp cài đặt, để hiện trong giao diện.
pub fn path_display() -> String {
    path().map(|p| p.display().to_string()).unwrap_or_default()
}

pub fn load() -> Config {
    if let Some(text) = path().and_then(|p| std::fs::read_to_string(p).ok()) {
        return parse(&text);
    }
    registry::import().unwrap_or_default()
}

pub fn save(c: &Config) {
    if let Some(p) = path() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, to_text(c));
    }
}

mod registry {
    use std::mem::size_of;
    use std::ptr::{null, null_mut};

    use layout::Role;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteKeyValueW, RegEnumValueW, RegGetValueW, RegOpenKeyExW,
        RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ, RRF_RT_REG_DWORD,
        RRF_RT_REG_SZ,
    };

    use super::Config;
    use crate::lang::Lang;
    use crate::wide;

    const OLD: &str = "Software\\SapXepCuaSo";
    const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const RUN_NAME: &str = "SapXepCuaSo";

    fn dword(key: &str, name: &str) -> Option<u32> {
        let (key, name) = (wide(key), wide(name));
        let mut value: u32 = 0;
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
        (code == 0).then_some(value)
    }

    fn string(key: &str, name: &str) -> Option<String> {
        let (key, name) = (wide(key), wide(name));
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                buf.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if code != 0 {
            return None;
        }
        let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    /// Names of the values under a key. / Tên các giá trị trong một khoá.
    fn value_names(key: &str) -> Vec<String> {
        let mut names = Vec::new();
        let key = wide(key);
        unsafe {
            let mut handle: HKEY = null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, KEY_READ, &mut handle) != 0 {
                return names;
            }
            for index in 0..2000 {
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                let code = RegEnumValueW(
                    handle,
                    index,
                    buf.as_mut_ptr(),
                    &mut len,
                    null(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                );
                if code != 0 {
                    break;
                }
                names.push(String::from_utf16_lossy(&buf[..len as usize]));
            }
            RegCloseKey(handle);
        }
        names
    }

    /// Settings of version 1.0. Learned ratios are not brought over: version 1.0 remembered them
    /// by shape only, the new ones belong to a group of apps.
    /// Cài đặt của bản 1.0. Tỉ lệ đã học không mang sang: bản 1.0 chỉ nhớ theo hình dạng, bản mới
    /// nhớ theo nhóm ứng dụng.
    pub fn import() -> Option<Config> {
        let (gap, auto) = (dword(OLD, "Gap"), dword(OLD, "Auto"));
        let language = string(OLD, "Language");
        let roles_key = format!("{OLD}\\Roles");
        let names = value_names(&roles_key);
        if gap.is_none() && auto.is_none() && language.is_none() && names.is_empty() {
            return None;
        }
        let mut c = Config {
            dirty: true,
            ..Config::default()
        };
        if let Some(g) = gap {
            c.gap = (g as i32).clamp(0, 64);
        }
        if let Some(a) = auto {
            c.auto = a != 0;
        }
        if let Some(l) = language {
            c.language = Lang::parse(&l);
        }
        for name in names {
            let role = string(&roles_key, &name).and_then(|r| Role::parse(&r));
            let app = format!("{}.exe", name.to_lowercase());
            if let (Some(role), true) = (role, super::valid_name(&app)) {
                c.roles.insert(app, role);
            }
        }
        Some(c)
    }

    /// The "start with Windows" entry exists. / Mục khởi động cùng Windows đang có.
    pub fn autostart_on() -> bool {
        string(RUN, RUN_NAME).is_some()
    }

    pub fn set_autostart(on: bool) {
        let (key, name) = (wide(RUN), wide(RUN_NAME));
        unsafe {
            if on {
                let Ok(exe) = std::env::current_exe() else {
                    return;
                };
                let command = wide(&format!("\"{}\"", exe.display()));
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    command.as_ptr().cast(),
                    (command.len() * 2) as u32,
                );
            } else {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
            }
        }
    }
}

pub use registry::{autostart_on, set_autostart};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_then_read_back_is_the_same() {
        let mut c = Config {
            auto: false,
            gap: 4,
            language: Lang::Vi,
            smart_shape: false,
            smart_ratio: false,
            keep_position: false,
            skip_small: false,
            max_tiles: 4,
            spread: false,
            rescue_pct: 44,
            rescue_new: false,
            ..Config::default()
        };
        c.roles.insert("windowsterminal.exe".into(), Role::Main);
        c.roles.insert("la=.exe".into(), Role::Float);
        c.weights.insert(
            "L:m2c|chrome.exe/code.exe".into(),
            vec![0.3125, 0.6875],
        );
        c.weights.insert(
            "L:m3h|(chrome.exe,windowsterminal.exe)/code.exe".into(),
            vec![0.45, 0.55],
        );
        c.mins.insert("zalo.exe".into(), (800, 600));
        c.shapes.insert("L:m3s0".into(), "m3c".into());
        c.keys.insert("undo".into(), Hotkey::parse("Ctrl+Alt+U"));
        c.keys.insert("auto".into(), None);
        assert_eq!(parse(&to_text(&c)), c);
        // Unknown commands and unusable keys keep the default. / Lệnh lạ và phím không dùng được thì giữ mặc định.
        assert!(parse("key=fly|Win+Alt+X\nkey=undo|A\nkey=auto\n").keys.is_empty());
        let default = Config::default();
        assert_eq!(parse(&to_text(&default)), default);
    }

    #[test]
    fn broken_lines_keep_the_defaults() {
        assert_eq!(parse(""), Config::default());
        assert_eq!(parse("nonsense\n=\nunknown=1\n"), Config::default());
        let c = parse(
            "gap=999\nrescue_pct=abc\nmax_tiles=abc\nrole=|main\nrole=Zalo.EXE|Side\nrole=x.exe|boss\nweight=k=0.5\nweight=k=0.5,abc\nweight=k=0.5,-1\nmin=zalo.exe|800\nmin=Zalo.exe|800|600\nshape=|m3c\nlanguage = vi \n",
        );
        assert_eq!(c.gap, 64);
        assert_eq!(c.max_tiles, 0);
        assert_eq!(c.rescue_pct, 75);
        assert!((c.rescue_share() - 0.75).abs() < 1e-9);
        assert_eq!(parse("rescue_pct=99").rescue_pct, 90);
        assert_eq!(c.roles.len(), 1);
        assert_eq!(c.roles["zalo.exe"], Role::Side);
        assert!(c.weights.is_empty());
        assert_eq!(c.mins["zalo.exe"], (800, 600));
        assert!(c.shapes.is_empty());
        assert_eq!(c.language, Lang::Vi);
    }

    #[test]
    fn default_roles_follow_the_options() {
        let mut c = Config::default();
        assert_eq!(c.role_of("zalo.exe", true), Role::Side);
        assert_eq!(c.role_of("calculatorapp.exe", true), Role::Float);
        // Unknown app without a maximize button: a dialog. / Ứng dụng lạ không có nút phóng to: hộp thoại.
        assert_eq!(c.role_of("tool.exe", false), Role::Float);
        assert_eq!(c.role_of("tool.exe", true), Role::Normal);
        // A known app is tiled even without the button. / Ứng dụng quen vẫn được xếp dù thiếu nút.
        assert_eq!(c.role_of("capcut.exe", false), Role::Main);
        c.roles.insert("tool.exe".into(), Role::Side);
        assert_eq!(c.role_of("tool.exe", false), Role::Side);
        c.skip_small = false;
        assert_eq!(c.role_of("calculatorapp.exe", true), Role::Normal);
        assert_eq!(c.role_of("other.exe", false), Role::Normal);
        c.forget();
        assert!(c.dirty && c.roles.len() == 1);
    }
}
