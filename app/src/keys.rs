//! The commands and the shortcut of each one, which the user can change.
//! Các lệnh và phím tắt của từng lệnh; người dùng đổi được.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN,
};

use crate::config::Config;
use crate::lang::t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    ArrangeHere,
    ArrangeAll,
    Undo,
    ToggleAuto,
    Equalize,
    NextLayout,
    /// Window in front back to a normal window in the middle of the screen.
    /// Đưa cửa sổ đang ở trước về dạng cửa sổ thường ở giữa màn hình.
    BringBack,
    /// Window in use to the first cell. / Đưa cửa sổ đang dùng lên ô đầu.
    Promote,
    /// Never arrange the window in use, or arrange it again. / Không xếp cửa sổ đang dùng, hoặc xếp lại nó.
    Hold,
}

impl Command {
    /// Every command with its name in the settings file and its default key (with Win+Alt). The
    /// position + 1 is the code other programs send, so new commands go to the end.
    /// Mọi lệnh kèm tên trong tệp cài đặt và phím mặc định (cùng Win+Alt). Vị trí + 1 là mã mà chương
    /// trình khác gửi tới, nên lệnh mới phải thêm vào cuối.
    pub const ALL: [(Command, &'static str, u8); 9] = [
        (Command::ArrangeHere, "arrange", b'A'),
        (Command::ArrangeAll, "arrange_all", b'S'),
        (Command::Undo, "undo", b'Z'),
        (Command::ToggleAuto, "auto", b'Q'),
        (Command::Equalize, "reset", b'E'),
        (Command::NextLayout, "next", b'W'),
        (Command::BringBack, "back", b'C'),
        (Command::Promote, "promote", b'X'),
        (Command::Hold, "hold", b'V'),
    ];

    pub fn code(self) -> usize {
        Command::ALL.iter().position(|c| c.0 == self).unwrap_or(0) + 1
    }

    pub fn from_code(code: usize) -> Option<Command> {
        Command::ALL.get(code.wrapping_sub(1)).map(|c| c.0)
    }

    pub fn id(self) -> &'static str {
        Command::ALL[self.code() - 1].1
    }

    pub fn default_key(self) -> Hotkey {
        Hotkey {
            mods: MOD_WIN | MOD_ALT,
            vk: Command::ALL[self.code() - 1].2 as u16,
        }
    }

    /// Shortcut in use; none when the user switched it off. / Phím đang dùng; không có khi người dùng đã tắt.
    pub fn key(self, cfg: &Config) -> Option<Hotkey> {
        match cfg.keys.get(self.id()) {
            Some(k) => *k,
            None => Some(self.default_key()),
        }
    }

    /// Shortcut as text, empty when there is none. / Phím tắt dạng chữ, rỗng khi không có.
    pub fn key_text(self, cfg: &Config) -> String {
        self.key(cfg).map(|k| k.to_string()).unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Command::ArrangeHere => t("Arrange this monitor", "Sắp xếp màn hình này"),
            Command::ArrangeAll => t("Arrange every monitor", "Sắp xếp mọi màn hình"),
            Command::Undo => t("Undo", "Hoàn tác"),
            Command::ToggleAuto => t("Auto arrange on/off", "Bật/tắt tự động sắp xếp"),
            Command::Equalize => t("Reset the ratios", "Đặt lại tỉ lệ"),
            Command::NextLayout => t("Another layout", "Kiểu chia khác"),
            Command::BringBack => t("Bring to the middle", "Đưa về giữa"),
            Command::Promote => t("Move to the first cell", "Đưa lên ô đầu"),
            Command::Hold => t("Leave this window alone", "Để yên cửa sổ này"),
        }
    }
}

/// A key with its modifiers. / Một phím cùng các phím bổ trợ.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hotkey {
    pub mods: HOT_KEY_MODIFIERS,
    pub vk: u16,
}

const MODS: [(HOT_KEY_MODIFIERS, &str); 4] = [
    (MOD_CONTROL, "Ctrl"),
    (MOD_WIN, "Win"),
    (MOD_ALT, "Alt"),
    (MOD_SHIFT, "Shift"),
];

/// Keys with a name of their own; letters, digits, F1..F24 and Num0..Num9 follow a rule.
/// Các phím có tên riêng; chữ cái, chữ số, F1..F24 và Num0..Num9 theo quy tắc.
const NAMED: [(u16, &str); 22] = [
    (0x20, "Space"),
    (0x21, "PgUp"),
    (0x22, "PgDn"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0xBA, ";"),
    (0xBB, "="),
    (0xBC, ","),
    (0xBD, "-"),
    (0xBE, "."),
    (0xBF, "/"),
    (0xC0, "`"),
    (0xDB, "["),
    (0xDC, "\\"),
    (0xDD, "]"),
    (0xDE, "'"),
];

fn vk_name(vk: u16) -> Option<String> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => Some((vk as u8 as char).to_string()),
        0x60..=0x69 => Some(format!("Num{}", vk - 0x60)),
        0x70..=0x87 => Some(format!("F{}", vk - 0x6F)),
        _ => NAMED.iter().find(|n| n.0 == vk).map(|n| n.1.to_string()),
    }
}

impl std::fmt::Display for Hotkey {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for (m, name) in MODS {
            if self.mods & m != 0 {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", vk_name(self.vk).unwrap_or_default())
    }
}

impl Hotkey {
    pub fn parse(text: &str) -> Option<Hotkey> {
        let mut mods = 0;
        let mut vk = None;
        for part in text.split('+').map(str::trim) {
            if let Some((m, _)) = MODS.iter().find(|m| m.1.eq_ignore_ascii_case(part)) {
                mods |= *m;
            } else if vk.is_some() {
                return None;
            } else {
                vk = Some((1..=0xFEu16).find(|v| vk_name(*v).is_some_and(|n| n.eq_ignore_ascii_case(part)))?);
            }
        }
        let key = Hotkey { mods, vk: vk? };
        key.usable().then_some(key)
    }

    /// Will not get in the way of ordinary typing and app shortcuts: Win with a key, two modifiers
    /// with a key, or one modifier with a function key (not Alt+F4).
    /// Không cản việc gõ và phím tắt thường của ứng dụng: Win kèm một phím, hai phím bổ trợ kèm một
    /// phím, hoặc một phím bổ trợ kèm phím chức năng (trừ Alt+F4).
    pub fn usable(&self) -> bool {
        let count = self.mods.count_ones();
        let function = (0x70..=0x87).contains(&self.vk);
        vk_name(self.vk).is_some()
            && !(self.mods == MOD_ALT && self.vk == 0x73)
            && (self.mods & MOD_WIN != 0 || count >= 2 || (count == 1 && function))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_codes_round_trip() {
        for (cmd, id, _) in Command::ALL {
            assert_eq!(Command::from_code(cmd.code()), Some(cmd));
            assert_eq!(cmd.id(), id);
        }
        assert_eq!(Command::from_code(0), None);
        // Codes used by `--now`, `--all` and the test scripts. / Mã mà `--now`, `--all` và script thử đang dùng.
        assert_eq!(Command::from_code(1), Some(Command::ArrangeHere));
        assert_eq!(Command::from_code(7), Some(Command::BringBack));
        assert_eq!(Command::from_code(10), None);
    }

    #[test]
    fn shortcuts_as_text() {
        assert_eq!(Command::ArrangeHere.default_key().to_string(), "Win+Alt+A");
        for text in ["Win+Alt+A", "Ctrl+Alt+F5", "Ctrl+Shift+Left", "Win+Num3", "Ctrl+F12", "Ctrl+Win+Alt+Shift+;"] {
            assert_eq!(Hotkey::parse(text).unwrap().to_string(), text);
        }
        assert_eq!(Hotkey::parse(" alt + win + a ").unwrap().to_string(), "Win+Alt+A");
        // Would block typing, copying or closing. / Sẽ cản việc gõ, chép hoặc đóng cửa sổ.
        for text in ["A", "Shift+A", "Ctrl+C", "Alt+F4", "F5", "Win+Alt", "Win+A+B", "Win+Tab", ""] {
            assert_eq!(Hotkey::parse(text), None, "{text}");
        }
    }

    #[test]
    fn changed_and_switched_off_keys() {
        let mut c = Config::default();
        assert_eq!(Command::Undo.key_text(&c), "Win+Alt+Z");
        c.keys.insert("undo".into(), Hotkey::parse("Ctrl+Alt+U"));
        assert_eq!(Command::Undo.key_text(&c), "Ctrl+Alt+U");
        c.keys.insert("undo".into(), None);
        assert_eq!(Command::Undo.key_text(&c), "");
        assert_eq!(Command::Undo.key(&c), None);
    }
}
