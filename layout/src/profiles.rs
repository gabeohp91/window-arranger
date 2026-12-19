//! Built-in app profiles: Window Arranger knows common programs and how much room each kind needs.
//! Hồ sơ ứng dụng có sẵn: Sắp xếp cửa sổ biết các chương trình hay dùng và mỗi loại cần bao nhiêu chỗ.
//!
//! App names are lower-case executable names such as `chrome.exe`.
//! Tên ứng dụng là tên tệp chạy viết thường, ví dụ `chrome.exe`.

use crate::Role;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    /// CAD, 3D, photo, video: wants the biggest cell. / CAD, 3D, ảnh, video: cần ô lớn nhất.
    Design,
    Editor,
    Browser,
    Office,
    Terminal,
    Files,
    Chat,
    Media,
    /// Small tools (calculator, snipping): left alone by default.
    /// Tiện ích nhỏ (máy tính, cắt ảnh màn hình): mặc định để yên.
    Utility,
    Other,
}

impl Kind {
    pub fn name(self, vi: bool) -> &'static str {
        match (self, vi) {
            (Kind::Design, false) => "Design",
            (Kind::Design, true) => "Thiết kế",
            (Kind::Editor, false) => "Code editor",
            (Kind::Editor, true) => "Soạn mã",
            (Kind::Browser, false) => "Browser",
            (Kind::Browser, true) => "Trình duyệt",
            (Kind::Office, false) => "Office",
            (Kind::Office, true) => "Văn phòng",
            (Kind::Terminal, false) => "Terminal",
            (Kind::Terminal, true) => "Dòng lệnh",
            (Kind::Files, false) => "Files",
            (Kind::Files, true) => "Quản lý tệp",
            (Kind::Chat, false) => "Chat",
            (Kind::Chat, true) => "Trò chuyện",
            (Kind::Media, false) => "Media",
            (Kind::Media, true) => "Nghe nhìn",
            (Kind::Utility, false) => "Utility",
            (Kind::Utility, true) => "Tiện ích",
            (Kind::Other, false) => "App",
            (Kind::Other, true) => "Ứng dụng",
        }
    }
}

use Kind::*;
use Role::{Float, Main, Normal, Side};

/// (executable, display name, kind, default role)
/// (tên tệp chạy, tên hiển thị, loại, vai trò mặc định)
const TABLE: &[(&str, &str, Kind, Role)] = &[
    ("acad.exe", "AutoCAD", Design, Main),
    ("blender.exe", "Blender", Design, Main),
    ("capcut.exe", "CapCut", Design, Main),
    ("photoshop.exe", "Photoshop", Design, Main),
    ("illustrator.exe", "Illustrator", Design, Main),
    ("indesign.exe", "InDesign", Design, Main),
    ("lightroom.exe", "Lightroom", Design, Main),
    ("adobe premiere pro.exe", "Premiere Pro", Design, Main),
    ("afterfx.exe", "After Effects", Design, Main),
    ("resolve.exe", "DaVinci Resolve", Design, Main),
    ("revit.exe", "Revit", Design, Main),
    ("sketchup.exe", "SketchUp", Design, Main),
    ("3dsmax.exe", "3ds Max", Design, Main),
    ("rhino.exe", "Rhino", Design, Main),
    ("figma.exe", "Figma", Design, Main),
    ("krita.exe", "Krita", Design, Main),
    ("inkscape.exe", "Inkscape", Design, Main),
    ("obs64.exe", "OBS Studio", Design, Main),
    ("googleearth.exe", "Google Earth Pro", Design, Normal),
    ("devenv.exe", "Visual Studio", Editor, Main),
    ("code.exe", "Visual Studio Code", Editor, Normal),
    ("antigravity.exe", "Antigravity", Editor, Normal),
    ("antigravity ide.exe", "Antigravity IDE", Editor, Normal),
    ("cursor.exe", "Cursor", Editor, Normal),
    ("windsurf.exe", "Windsurf", Editor, Normal),
    ("zed.exe", "Zed", Editor, Normal),
    ("notepad++.exe", "Notepad++", Editor, Normal),
    ("sublime_text.exe", "Sublime Text", Editor, Normal),
    ("idea64.exe", "IntelliJ IDEA", Editor, Normal),
    ("pycharm64.exe", "PyCharm", Editor, Normal),
    ("webstorm64.exe", "WebStorm", Editor, Normal),
    ("rustrover64.exe", "RustRover", Editor, Normal),
    ("studio64.exe", "Android Studio", Editor, Normal),
    ("chrome.exe", "Google Chrome", Browser, Normal),
    ("msedge.exe", "Microsoft Edge", Browser, Normal),
    ("firefox.exe", "Firefox", Browser, Normal),
    ("brave.exe", "Brave", Browser, Normal),
    ("opera.exe", "Opera", Browser, Normal),
    ("vivaldi.exe", "Vivaldi", Browser, Normal),
    ("browser.exe", "Cốc Cốc", Browser, Normal),
    ("arc.exe", "Arc", Browser, Normal),
    ("zen.exe", "Zen Browser", Browser, Normal),
    ("winword.exe", "Microsoft Word", Office, Normal),
    ("excel.exe", "Microsoft Excel", Office, Normal),
    ("powerpnt.exe", "Microsoft PowerPoint", Office, Normal),
    ("outlook.exe", "Microsoft Outlook", Office, Normal),
    ("olk.exe", "Outlook", Office, Normal),
    ("onenote.exe", "Microsoft OneNote", Office, Normal),
    ("wps.exe", "WPS Writer", Office, Normal),
    ("et.exe", "WPS Spreadsheets", Office, Normal),
    ("wpp.exe", "WPS Presentation", Office, Normal),
    ("soffice.bin", "LibreOffice", Office, Normal),
    ("acrobat.exe", "Adobe Acrobat", Office, Normal),
    ("acrord32.exe", "Adobe Reader", Office, Normal),
    ("foxitpdfreader.exe", "Foxit PDF Reader", Office, Normal),
    ("sumatrapdf.exe", "SumatraPDF", Office, Normal),
    ("notepad.exe", "Notepad", Office, Normal),
    ("obsidian.exe", "Obsidian", Office, Normal),
    ("notion.exe", "Notion", Office, Normal),
    ("windowsterminal.exe", "Windows Terminal", Terminal, Normal),
    ("cmd.exe", "Command Prompt", Terminal, Normal),
    ("powershell.exe", "Windows PowerShell", Terminal, Normal),
    ("pwsh.exe", "PowerShell", Terminal, Normal),
    ("conhost.exe", "Console", Terminal, Normal),
    ("openconsole.exe", "Console", Terminal, Normal),
    ("wezterm-gui.exe", "WezTerm", Terminal, Normal),
    ("alacritty.exe", "Alacritty", Terminal, Normal),
    ("mintty.exe", "Git Bash", Terminal, Normal),
    ("explorer.exe", "File Explorer", Files, Normal),
    ("totalcmd64.exe", "Total Commander", Files, Normal),
    ("quanlytep.exe", "Quản lý tệp", Files, Normal),
    ("everything.exe", "Everything", Files, Normal),
    ("zalo.exe", "Zalo", Chat, Side),
    ("telegram.exe", "Telegram", Chat, Side),
    ("discord.exe", "Discord", Chat, Side),
    ("slack.exe", "Slack", Chat, Side),
    ("ms-teams.exe", "Microsoft Teams", Chat, Side),
    ("teams.exe", "Microsoft Teams", Chat, Side),
    ("whatsapp.exe", "WhatsApp", Chat, Side),
    ("signal.exe", "Signal", Chat, Side),
    ("messenger.exe", "Messenger", Chat, Side),
    ("skype.exe", "Skype", Chat, Side),
    ("viber.exe", "Viber", Chat, Side),
    ("line.exe", "LINE", Chat, Side),
    ("spotify.exe", "Spotify", Media, Side),
    ("vlc.exe", "VLC", Media, Normal),
    ("mpc-hc64.exe", "MPC-HC", Media, Normal),
    ("potplayermini64.exe", "PotPlayer", Media, Normal),
    ("wmplayer.exe", "Windows Media Player", Media, Normal),
    ("microsoft.media.player.exe", "Media Player", Media, Normal),
    ("calculatorapp.exe", "Calculator", Utility, Float),
    ("calc.exe", "Calculator", Utility, Float),
    ("snippingtool.exe", "Snipping Tool", Utility, Float),
    ("screensketch.exe", "Snip & Sketch", Utility, Float),
    ("magnify.exe", "Magnifier", Utility, Float),
    ("osk.exe", "On-Screen Keyboard", Utility, Float),
    ("charmap.exe", "Character Map", Utility, Float),
    ("powertoys.colorpickerui.exe", "Color Picker", Utility, Float),
];

fn lookup(app: &str) -> Option<&'static (&'static str, &'static str, Kind, Role)> {
    TABLE.iter().find(|m| m.0 == app)
}

pub fn kind(app: &str) -> Kind {
    lookup(app).map(|m| m.2).unwrap_or(Other)
}

/// Role used when the user has not chosen one. / Vai trò dùng khi người dùng chưa chọn.
pub fn default_role(app: &str) -> Role {
    lookup(app).map(|m| m.3).unwrap_or(Normal)
}

/// Name shown to the user: the familiar name when known, otherwise the file name without `.exe`.
/// Tên hiện cho người dùng: tên quen thuộc nếu biết, không thì tên tệp bỏ đuôi `.exe`.
pub fn display_name(app: &str) -> String {
    match lookup(app) {
        Some(m) => m.1.to_string(),
        None => app.strip_suffix(".exe").unwrap_or(app).to_string(),
    }
}

/// How much room a window would like, in real pixels. / Cửa sổ muốn bao nhiêu chỗ, tính bằng pixel thật.
#[derive(Clone, Copy, Debug)]
pub struct Want {
    /// Comfortable width and height. / Bề rộng và chiều cao dễ dùng.
    pub w: f64,
    pub h: f64,
    /// Importance: heavier windows get more of the screen. / Độ quan trọng: nặng hơn thì được nhiều màn hình hơn.
    pub weight: f64,
    /// Preferred width / height. / Tỉ lệ rộng / cao ưa thích.
    pub aspect: f64,
}

/// `scale` is the monitor scaling (1.0 = 96 DPI). / `scale` là độ phóng của màn hình (1.0 = 96 DPI).
pub fn want(kind: Kind, role: Role, scale: f64) -> Want {
    let (mut w, h, mut weight, aspect): (f64, f64, f64, f64) = match kind {
        Design => (1280.0, 800.0, 3.0, 1.6),
        Editor => (1000.0, 700.0, 2.2, 1.4),
        Browser => (960.0, 700.0, 2.0, 1.3),
        Office => (900.0, 700.0, 2.0, 1.2),
        Terminal => (680.0, 400.0, 1.2, 1.6),
        Files => (720.0, 480.0, 1.2, 1.4),
        Chat => (440.0, 600.0, 1.0, 0.7),
        Media => (640.0, 420.0, 1.0, 1.6),
        Utility => (400.0, 400.0, 0.8, 1.0),
        Other => (800.0, 560.0, 1.6, 1.4),
    };
    match role {
        Role::Main => weight *= 1.5,
        Role::Side => {
            weight *= 0.6;
            w = w.min(480.0);
        }
        _ => {}
    }
    Want {
        w: w * scale,
        h: h * scale,
        weight,
        aspect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_has_no_duplicates_and_is_lower_case() {
        for (i, a) in TABLE.iter().enumerate() {
            assert_eq!(a.0, a.0.to_lowercase(), "{}", a.0);
            assert!(TABLE[i + 1..].iter().all(|b| b.0 != a.0), "{}", a.0);
        }
    }

    #[test]
    fn known_and_unknown_apps() {
        assert_eq!(kind("chrome.exe"), Browser);
        assert_eq!(default_role("zalo.exe"), Side);
        assert_eq!(default_role("acad.exe"), Main);
        assert_eq!(default_role("calculatorapp.exe"), Float);
        assert_eq!(kind("my_tool.exe"), Other);
        assert_eq!(default_role("my_tool.exe"), Normal);
        assert_eq!(display_name("my_tool.exe"), "my_tool");
        assert_eq!(display_name("code.exe"), "Visual Studio Code");
    }

    #[test]
    fn role_changes_the_demand() {
        let normal = want(Editor, Normal, 1.0);
        assert!(want(Editor, Main, 1.0).weight > normal.weight);
        assert!(want(Editor, Side, 1.0).w <= 480.0);
        assert_eq!(want(Editor, Normal, 1.5).w, normal.w * 1.5);
    }
}
