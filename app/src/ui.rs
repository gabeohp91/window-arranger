//! Content of the settings window, redrawn whole every time, in the design language shared with
//! Gõ Việt: a sidebar (name block, six tabs, the auto-arrange switch) and a glass panel of cards.
//! `paint` needs only a surface and data, not a window, so it also renders the pages to image files.
//! Each paint returns the clickable areas; the window hit-tests the mouse against them.
//! Nội dung cửa sổ cài đặt, vẽ lại toàn bộ mỗi lần, theo ngôn ngữ thiết kế chung với Gõ Việt: một
//! thanh bên (khối tên, sáu tab, công tắc tự động) và một tấm kính chứa các thẻ.
//! `paint` chỉ cần mặt vẽ và dữ liệu, không cần cửa sổ, nên dùng được cả để vẽ các trang ra tệp ảnh.
//! Mỗi lần vẽ trả về các vùng bấm được; cửa sổ dò chuột theo đó.

#![allow(clippy::too_many_arguments)]

use std::collections::BTreeMap;

use layout::{profiles, Kind, Plan, Rect, Role, Tile};

use crate::config::{Config, Style};
pub use crate::desktops::Info as DeskInfo;
use crate::draw::{mix, Align, Color, Painter, Size, Tone};
use crate::icon;
use crate::keys::Command;
use crate::lang::{is_vi, t, Lang};
use crate::win::{Skipped, Why};

/// Size of the client area in logical pixels. / Kích thước vùng vẽ, theo điểm ảnh lô-gic.
pub const W: f32 = 860.0;
pub const H: f32 = 560.0;
const OUTER: f32 = 8.0;
const SIDE_W: f32 = 192.0;
const SIDE_H: f32 = H - 2.0 * OUTER;
const PANEL_X: f32 = OUTER + SIDE_W + 8.0;
const PANEL_W: f32 = W - PANEL_X - OUTER;
/// Area for cards inside the panel. / Vùng đặt thẻ bên trong tấm nội dung.
const X0: f32 = PANEL_X + 12.0;
const W0: f32 = PANEL_W - 24.0;
const Y0: f32 = OUTER + 12.0;
const H0: f32 = SIDE_H - 24.0;
const GAP: f32 = 8.0;
const ROW: f32 = 48.0;
pub const APP_ROW: f32 = 46.0;
/// Apps: height above the list (view buttons and one line of text).
/// Ứng dụng: chiều cao phần trên danh sách (nút chọn chế độ xem và một dòng chữ).
const LIST_TOP: f32 = 68.0;
/// Apps: height of the visible part of the list. / Ứng dụng: chiều cao phần danh sách nhìn thấy.
pub const LIST_H: f32 = H0 - LIST_TOP;
/// The same for the windows not arranged, below the card of the last used window.
/// Tương tự cho danh sách cửa sổ không được xếp, nằm dưới thẻ cửa sổ vừa dùng.
const SKIPPED_H: f32 = LIST_H - ROW - GAP;
/// Overview: height of the layout preview card. / Tổng quan: chiều cao thẻ xem trước bố cục.
const PREVIEW_H: f32 = H0 - GAP - 3.0 * ROW;
/// Overview: width of the button column in the preview card. / Tổng quan: bề rộng cột nút.
const BUTTONS_W: f32 = 200.0;
/// Displays: height of the monitor map card. / Màn hình: chiều cao thẻ sơ đồ màn hình.
const MAP_H: f32 = H0 - GAP - ROW - GAP - 3.0 * ROW;
/// About: height of the notes card. / Giới thiệu: chiều cao thẻ lưu ý.
const NOTES_H: f32 = 36.0 + 7.0 * 26.0 + 12.0;

// Checked at compile time: every page fits in the panel. / Kiểm lúc biên dịch: mọi trang vừa tấm nội dung.
const _: () = {
    assert!(PREVIEW_H >= 260.0);
    assert!(MAP_H >= 200.0);
    assert!(3.0 * ROW + GAP + 2.0 * ROW + GAP + 200.0 <= H0);
    assert!(9.0 * APP_ROW + GAP + 92.0 <= H0);
    assert!(72.0 + GAP + ROW + GAP + NOTES_H <= H0);
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Overview,
    Layout,
    Screens,
    Apps,
    Keys,
    About,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Page::Overview,
        Page::Layout,
        Page::Screens,
        Page::Apps,
        Page::Keys,
        Page::About,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Page::Overview => "overview",
            Page::Layout => "layout",
            Page::Screens => "screens",
            Page::Apps => "apps",
            Page::Keys => "keys",
            Page::About => "about",
        }
    }
}

/// What to do when the user clicks an area. / Việc cần làm khi người dùng bấm vào một vùng.
#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Page(Page),
    ToggleAuto,
    ArrangeHere,
    ArrangeAll,
    NextLayout,
    Undo,
    Gap(i32),
    Language(Lang),
    Autostart,
    /// Same ratios again on the current monitor. / Đặt lại tỉ lệ màn hình đang dùng.
    Equalize,
    /// Leave the last used window alone, or arrange it again. / Để yên cửa sổ vừa dùng, hoặc xếp lại nó.
    Hold,
    /// Arrange again a window that was left alone. / Xếp lại một cửa sổ đang để yên.
    Release(isize),
    /// Apps page: show the windows that are not arranged. / Trang Ứng dụng: xem các cửa sổ không được xếp.
    ShowSkipped(bool),
    /// Wait for a new shortcut for a command. / Chờ phím tắt mới cho một lệnh.
    Key(Command),
    KeyDefault(Command),
    KeysDefault,
    Style(Style),
    KeepPosition,
    SkipSmall,
    MaxTiles(usize),
    Forget,
    /// Open the role menu of an app. / Mở menu chọn vai trò của một ứng dụng.
    RoleMenu(String),
    /// The same, from the row of one window. / Như trên, từ dòng của một cửa sổ.
    RoleOf(isize, String),
    /// Drop the role the user chose for an app. / Bỏ vai trò người dùng đã chọn cho ứng dụng.
    ClearRole(String),
    OpenFolder,
    /// Bring the last window back to the middle. / Đưa cửa sổ vừa dùng về giữa.
    BringBack,
    Spread,
    /// Share of the screen area for a window brought back, in percent. / Phần trăm diện tích màn hình cho cửa sổ được đưa về.
    RescuePct(u8),
    RescueNew,
    /// The scroll bar of the app list. / Thanh cuộn của danh sách ứng dụng.
    Scroll,
}

/// Clickable area in real pixels of the window. / Vùng bấm được, theo điểm ảnh thật của cửa sổ.
#[derive(Clone, Debug)]
pub struct Hit {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub action: Action,
}

impl Hit {
    pub fn contains(&self, at: (i32, i32)) -> bool {
        at.0 >= self.x && at.0 < self.x + self.w && at.1 >= self.y && at.1 < self.y + self.h
    }
}

/// One cell of the layout preview. / Một ô trong hình xem trước bố cục.
#[derive(Clone, Debug)]
pub struct PreviewCell {
    pub rect: Rect,
    pub label: String,
    pub kind: Kind,
    /// Windows sharing this cell. / Số cửa sổ dùng chung ô này.
    pub count: usize,
    /// Holds the window last used. / Chứa cửa sổ vừa dùng.
    pub active: bool,
}

/// What arranging now would give on the current monitor. / Kết quả nếu sắp xếp ngay trên màn hình đang dùng.
#[derive(Clone, Debug)]
pub struct Preview {
    /// Work area of the monitor. / Vùng làm việc của màn hình.
    pub area: Rect,
    pub cells: Vec<PreviewCell>,
    pub shape: String,
    pub sides: usize,
    pub windows: usize,
    pub monitors: usize,
    /// The main monitor. / Màn hình chính.
    pub primary: bool,
}

impl Preview {
    pub fn empty(area: Rect, monitors: usize) -> Preview {
        Preview {
            area,
            cells: Vec::new(),
            shape: String::new(),
            sides: 0,
            windows: 0,
            monitors,
            primary: false,
        }
    }

    pub fn from_plan(area: Rect, plan: &Plan, tiles: &[Tile], active: isize, monitors: usize) -> Preview {
        let mut cells: Vec<PreviewCell> = Vec::new();
        for (i, r) in &plan.cells {
            let tile = &tiles[*i];
            let is_active = tile.id == active;
            match cells.iter_mut().find(|c| c.rect == *r) {
                Some(c) => {
                    c.count += 1;
                    c.active |= is_active;
                }
                None => cells.push(PreviewCell {
                    rect: *r,
                    label: profiles::display_name(&tile.app),
                    kind: tile.kind,
                    count: 1,
                    active: is_active,
                }),
            }
        }
        Preview {
            area,
            cells,
            shape: plan.shape.clone(),
            sides: tiles.iter().filter(|t| t.role == Role::Side).count(),
            windows: tiles.len(),
            monitors,
            primary: false,
        }
    }
}

/// Data shown in the window, taken at paint time. / Dữ liệu hiện lên giao diện, chụp lại lúc vẽ.
#[derive(Clone, Debug)]
pub struct UiData {
    pub cfg: Config,
    pub autostart: bool,
    /// The monitor in use. / Màn hình đang dùng.
    pub preview: Option<Preview>,
    /// Every monitor of the current desktop. / Mọi màn hình của desktop hiện tại.
    pub screens: Vec<Preview>,
    pub current_screen: usize,
    /// Current virtual desktop, when there are several. / Desktop ảo hiện tại, khi có nhiều desktop.
    pub desktop: Option<DeskInfo>,
    /// Apps with a window open, topmost first. / Các ứng dụng đang có cửa sổ mở, trên cùng trước.
    pub open: Vec<String>,
    pub last_app: Option<String>,
    /// App and title of the window "bring to the middle" would take.
    /// Ứng dụng và tiêu đề của cửa sổ mà lệnh "đưa về giữa" sẽ nhận.
    pub back: Option<(String, String)>,
    /// Shortcuts another program holds. / Phím tắt đang bị chương trình khác giữ.
    pub taken: Vec<Command>,
    /// Windows on screen that are not arranged. / Các cửa sổ đang hiện mà không được xếp.
    pub skipped: Vec<Skipped>,
    /// The window used last and whether it is left alone. / Cửa sổ vừa dùng và nó có đang được để yên không.
    pub this: Option<(String, bool)>,
    pub config_path: String,
}

impl UiData {
    /// Sample data for `--demo` and `--capture-ui`. / Dữ liệu mẫu cho `--demo` và `--capture-ui`.
    pub fn sample() -> UiData {
        let mut cfg = Config::default();
        cfg.roles.insert("windowsterminal.exe".into(), Role::Main);
        cfg.roles.insert("obs64.exe".into(), Role::Float);
        cfg.weights.insert("L:m2c|chrome.exe/code.exe".into(), vec![0.45, 0.55]);
        cfg.mins.insert("zalo.exe".into(), (360, 500));
        let area = Rect::new(0, 0, 2560, 1392);
        let apps = ["code.exe", "chrome.exe", "windowsterminal.exe", "zalo.exe"];
        let mut tiles: Vec<Tile> = apps
            .iter()
            .enumerate()
            .map(|(i, a)| Tile::new(i as isize + 1, a, cfg.role_of(a, true)))
            .collect();
        for (i, t) in tiles.iter_mut().enumerate() {
            t.now = Some(Rect::new(i as i32 * 600, 0, 900, 1300));
        }
        let g = cfg.gap;
        let shape = |tiles: &[Tile], area: Rect, active: isize| {
            let inner = Rect::new(area.x + g, area.y + g, area.w - 2 * g, area.h - 2 * g);
            let mut p = match layout::plan(tiles, inner, &cfg.options(1.0), &cfg.weights, &BTreeMap::new(), true) {
                Some(plan) => Preview::from_plan(area, &plan, tiles, active, 2),
                None => Preview::empty(area, 2),
            };
            p.primary = area.x == 0;
            p
        };
        let main = shape(&tiles, area, 2);
        // A second monitor to the right with two windows. / Màn hình thứ hai bên phải có hai cửa sổ.
        let side_area = Rect::new(2560, 240, 1920, 1032);
        let side_tiles: Vec<Tile> = ["explorer.exe", "excel.exe"]
            .iter()
            .enumerate()
            .map(|(i, a)| Tile::new(i as isize + 11, a, cfg.role_of(a, true)))
            .collect();
        let side = shape(&side_tiles, side_area, 0);
        UiData {
            preview: Some(main.clone()),
            screens: vec![main, side],
            current_screen: 0,
            desktop: Some(DeskInfo {
                index: 2,
                count: 3,
                name: "Desktop 2".into(),
            }),
            cfg,
            autostart: true,
            open: [
                "code.exe",
                "chrome.exe",
                "windowsterminal.exe",
                "zalo.exe",
                "explorer.exe",
                "excel.exe",
                "acad.exe",
            ]
            .map(String::from)
            .to_vec(),
            last_app: Some("chrome.exe".into()),
            back: Some(("chrome.exe".into(), "Quarterly report – Google Docs".into())),
            taken: vec![Command::Promote],
            skipped: [
                ("mspaint.exe", "Sketch.png - Paint", Why::Held),
                ("obs64.exe", "OBS 31.0 - Profile: Untitled", Why::Role),
                ("calculatorapp.exe", "Calculator", Why::Small),
                ("powertoys.exe", "Color picker", Why::Pinned),
            ]
            .iter()
            .enumerate()
            .map(|(i, (app, title, why))| Skipped {
                h: 101 + i as isize,
                app: app.to_string(),
                title: title.to_string(),
                why: *why,
            })
            .collect(),
            this: Some((window_name("chrome.exe", "Quarterly report – Google Docs"), false)),
            config_path: "C:\\Users\\you\\AppData\\Roaming\\SapXepCuaSo\\config.ini".into(),
        }
    }

    /// Apps in the list: open ones first, then those with a chosen role, each part by name, so that
    /// rows do not jump around when the user switches windows.
    /// Các ứng dụng trong danh sách: đang mở trước, rồi tới các ứng dụng đã chọn vai trò, mỗi phần xếp
    /// theo tên để các dòng không nhảy chỗ khi người dùng chuyển cửa sổ.
    pub fn apps(&self) -> Vec<String> {
        let mut list: Vec<String> = Vec::new();
        for app in self.open.iter().chain(self.cfg.roles.keys()) {
            if app != "?" && !app.is_empty() && !list.contains(app) {
                list.push(app.clone());
            }
        }
        list.sort_by_cached_key(|a| (!self.open.contains(a), profiles::display_name(a).to_lowercase(), a.clone()));
        list
    }
}

/// Interaction state, input of every paint. / Trạng thái tương tác, đầu vào của mỗi lần vẽ.
#[derive(Clone)]
pub struct ViewState {
    pub page: Page,
    /// Mouse in real pixels; (-1, -1) when outside. / Vị trí chuột theo điểm ảnh thật; (-1, -1) khi ở ngoài.
    pub mouse: (i32, i32),
    pub pressed: Option<Action>,
    pub focus: Option<Action>,
    /// Apps page: the windows that are not arranged. / Trang Ứng dụng: các cửa sổ không được xếp.
    pub skipped: bool,
    /// The command waiting for a new shortcut. / Lệnh đang chờ phím tắt mới.
    pub capture: Option<Command>,
    /// How far the app list is scrolled. / Danh sách ứng dụng đã cuộn xuống bao nhiêu.
    pub scroll: f32,
    /// Short message at the bottom. / Lời báo ngắn ở đáy.
    pub toast: Option<String>,
}

impl ViewState {
    pub fn new(page: Page) -> ViewState {
        ViewState {
            page,
            mouse: (-1, -1),
            pressed: None,
            focus: None,
            skipped: false,
            capture: None,
            scroll: 0.0,
            toast: None,
        }
    }
}

/// Scroll bar of the app list, in real pixels. / Thanh cuộn của danh sách ứng dụng, theo điểm ảnh thật.
#[derive(Clone, Copy, Debug)]
pub struct ScrollBar {
    pub top: f32,
    pub track: f32,
    pub thumb: f32,
    pub len: f32,
}

impl ScrollBar {
    /// Scroll position that puts the top of the thumb at `y`. / Vị trí cuộn khi đầu con trượt nằm ở `y`.
    pub fn scroll_at(&self, y: f32, max: f32) -> f32 {
        let room = (self.track - self.len).max(1.0);
        ((y - self.top) / room * max).clamp(0.0, max)
    }
}

/// Scroll position closest to `now` that shows the row of the control.
/// Vị trí cuộn gần `now` nhất mà vẫn thấy dòng chứa điều khiển này.
pub fn scroll_to(d: &UiData, action: &Action, now: f32) -> f32 {
    let (row, view) = match action {
        Action::RoleMenu(app) | Action::ClearRole(app) => (d.apps().iter().position(|a| a == app), LIST_H),
        Action::RoleOf(h, _) | Action::Release(h) => (d.skipped.iter().position(|s| s.h == *h), SKIPPED_H),
        _ => return now,
    };
    match row {
        Some(i) => {
            let top = i as f32 * APP_ROW;
            now.min(top).max(top + APP_ROW - view + 2.0)
        }
        None => now,
    }
}

pub struct Painted {
    pub hits: Vec<Hit>,
    /// Every control of the page in Tab order. / Mọi điều khiển của trang theo thứ tự Tab.
    pub tabs: Vec<Action>,
    pub max_scroll: f32,
    pub bar: Option<ScrollBar>,
}

pub fn app_name() -> &'static str {
    t("Window Arranger", "Sắp xếp cửa sổ")
}

/// A window in words: app and title. / Cửa sổ dạng chữ: ứng dụng và tiêu đề.
pub fn window_name(app: &str, title: &str) -> String {
    if app.is_empty() || app == "?" {
        return title.to_string();
    }
    let name = profiles::display_name(app);
    if title.is_empty() {
        name
    } else if title.contains(&name) {
        title.to_string()
    } else {
        format!("{name}: {title}")
    }
}

/// Why a window is not arranged, in plain words. / Lý do một cửa sổ không được xếp, bằng lời.
fn why_text(why: Why) -> &'static str {
    match why {
        Why::Held => t("you left this window alone", "bạn bảo để yên cửa sổ này"),
        Why::Middle => t("in the middle until the next arrange", "đang ở giữa tới lần Sắp xếp kế tiếp"),
        Why::Role => t("role of the app: leave alone", "vai trò của ứng dụng: để yên"),
        Why::Small => t("small tool or dialog", "tiện ích nhỏ hoặc hộp thoại"),
        Why::Pinned => t("pinned on top", "đang ghim trên cùng"),
        Why::FixedSize => t("its size cannot change", "không đổi được kích thước"),
        Why::Zoomed => t("maximized", "đang phóng to"),
    }
}

/// Description with the shortcut in front, when there is one. / Mô tả kèm phím tắt ở đầu, nếu có.
fn with_key(cfg: &Config, cmd: Command, text: &str) -> String {
    match cmd.key(cfg) {
        Some(k) => format!("{k} · {text}"),
        None => text.to_string(),
    }
}

pub fn role_name(role: Role) -> &'static str {
    match role {
        Role::Main => t("Main", "Chính"),
        Role::Normal => t("Normal", "Thường"),
        Role::Side => t("Side column", "Cột phụ"),
        Role::Float => t("Leave alone", "Để yên"),
    }
}

/// Label of the role button of an app. / Nhãn nút chọn vai trò của một ứng dụng.
pub fn role_label(cfg: &Config, app: &str) -> String {
    match cfg.roles.get(app) {
        Some(r) => role_name(*r).to_string(),
        None => format!(
            "{}: {}",
            t("Auto", "Tự động"),
            role_name(cfg.default_role(app, true))
        ),
    }
}

/// Plain words for a shape id such as `m3h`. / Tên dễ hiểu của một mã kiểu chia như `m3h`.
pub fn shape_name(shape: &str, sides: usize) -> String {
    let rest = shape.strip_prefix('m').unwrap_or(shape);
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let k: usize = digits.parse().unwrap_or(0);
    let kind = &rest[digits.len()..];
    let main = match kind {
        _ if k <= 1 => t("one big cell", "một ô lớn").to_string(),
        "c" => format!("{k} {}", t("columns", "cột")),
        "v" => format!("{k} {}", t("rows", "hàng")),
        "h" => t("lead cell + column", "ô chính + cột").to_string(),
        "t" => t("lead cell + row", "ô chính + hàng").to_string(),
        _ => match kind.strip_prefix('r') {
            Some(n) => format!("{} {n} {}", t("grid,", "lưới"), t("rows", "hàng")),
            None => kind.to_string(),
        },
    };
    if sides > 0 {
        format!("{main} + {}", t("side column", "cột phụ"))
    } else {
        main
    }
}

/// Tone of an app's icon tile by its kind. / Sắc ô biểu tượng theo loại ứng dụng.
fn tone_of(kind: Kind) -> Tone {
    match kind {
        Kind::Design => Tone::Orange,
        Kind::Editor => Tone::Purple,
        Kind::Browser => Tone::Blue,
        Kind::Office => Tone::Sky,
        Kind::Terminal => Tone::Gray,
        Kind::Files => Tone::Amber,
        Kind::Chat => Tone::Pink,
        Kind::Media => Tone::Green,
        Kind::Utility => Tone::Gray,
        Kind::Other => Tone::Amber,
    }
}

fn initial(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

/// Icon tile at the start of a row: tone, content, text size. / Ô biểu tượng đầu dòng: sắc, nội dung, cỡ chữ.
type IconTile<'a> = (Tone, &'a str, Size);

struct Btn {
    hover: bool,
    press: bool,
    focus: bool,
}

struct Ui<'a, 'b> {
    p: &'a Painter<'b>,
    st: &'a ViewState,
    hits: Vec<Hit>,
    tabs: Vec<Action>,
    /// Vertical range where clicks count (inside the scrolled list). / Khoảng dọc được phép bấm (trong danh sách cuộn).
    limit: Option<(f32, f32)>,
}

impl Ui<'_, '_> {
    /// Record a clickable area and tell what the mouse and keyboard are doing with it.
    /// Ghi nhận một vùng bấm được và cho biết chuột, bàn phím đang làm gì với nó.
    fn register(&mut self, x: f32, y: f32, w: f32, h: f32, action: Action) -> Btn {
        if action != Action::Scroll {
            self.tabs.push(action.clone());
        }
        let (mut top, mut bottom) = (y, y + h);
        if let Some((a, b)) = self.limit {
            top = top.max(a);
            bottom = bottom.min(b);
            if bottom - top < 4.0 {
                return Btn {
                    hover: false,
                    press: false,
                    focus: false,
                };
            }
        }
        let s = self.p.scale;
        let hit = Hit {
            x: (x * s) as i32,
            y: (top * s) as i32,
            w: (w * s) as i32,
            h: ((bottom - top) * s) as i32,
            action,
        };
        let hover = hit.contains(self.st.mouse);
        let btn = Btn {
            hover,
            press: hover && self.st.pressed.as_ref() == Some(&hit.action),
            focus: self.st.focus.as_ref() == Some(&hit.action),
        };
        self.hits.push(hit);
        btn
    }

    fn hover_bg(&self, b: &Btn, bg: Color) -> Color {
        let text = self.p.colors.text;
        if b.press {
            mix(bg, text, 0.14)
        } else if b.hover {
            mix(bg, text, 0.07)
        } else {
            bg
        }
    }

    /// Keyboard focus ring. / Vòng tiêu điểm bàn phím.
    fn focus_ring(&self, x: f32, y: f32, w: f32, h: f32, r: f32, bg: Color) {
        let c = self.p.colors;
        self.p.fill(x - 3.5, y - 3.5, w + 7.0, h + 7.0, r + 3.5, c.text);
        self.p.fill(x - 2.0, y - 2.0, w + 4.0, h + 4.0, r + 2.0, bg);
    }

    /// Two-colour selection ring with a soft glow; the inside is lightly tinted.
    /// Vòng chọn hai màu có quầng sáng; lòng phủ nhẹ hai màu đó.
    fn selected_ring(&self, x: f32, y: f32, w: f32, h: f32, r: f32, bg: Color, hover: bool) {
        let c = self.p.colors;
        let (a, b) = (c.accent, c.ring2);
        let s = self.p.scale;
        // Ring width in whole real pixels so both sides match. / Bề dày viền tính theo điểm ảnh thật nguyên.
        let d = (1.5 * s).round().max(1.0) / s;
        let p = self.p;
        p.fill_gradient(x - 2.0 * d, y - 2.0 * d, w + 4.0 * d, h + 4.0 * d, r + 2.0 * d, (a, 0.10), (b, 0.10), true);
        p.fill_gradient(x - d, y - d, w + 2.0 * d, h + 2.0 * d, r + d, (a, 0.20), (b, 0.20), true);
        p.fill_gradient(x, y, w, h, r, (a, 1.0), (b, 1.0), true);
        let (ix, iy, iw, ih, ir) = (x + d, y + d, w - 2.0 * d, h - 2.0 * d, (r - d).max(0.0));
        p.fill(ix, iy, iw, ih, ir, bg);
        p.fill_gradient(ix, iy, iw, ih, ir, (a, 0.16), (b, 0.05), false);
        if hover {
            p.fill_alpha(ix, iy, iw, ih, ir, c.text, 0.06);
        }
    }

    /// Glass panel: big rounded surface, thin border, light on the top edge.
    /// Tấm kính: mặt lớn bo góc, viền mảnh, cạnh trên có vệt sáng.
    fn glass(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let c = self.p.colors;
        let d = self.p.px();
        self.p.fill_border(x, y, w, h, r, c.surface, c.border);
        self.p.fill(x + r, y + d, w - 2.0 * r, d, 0.0, c.edge_light);
    }

    fn card(&self, x: f32, y: f32, w: f32, h: f32) {
        let c = self.p.colors;
        self.p.fill_border(x, y, w, h, 12.0, c.surface2, c.border);
    }

    fn icon_tile(&self, x: f32, y: f32, side: f32, tile: IconTile) {
        let (bg, fg) = self.p.colors.tile(tile.0);
        self.p.fill(x, y, side, side, side * 0.29, bg);
        self.p.text(tile.1, x, y, side, side, tile.2, fg, Align::Center);
    }

    fn app_tile(&self, x: f32, y: f32, side: f32, app: &str) {
        let (bg, fg) = self.p.colors.tile(tone_of(profiles::kind(app)));
        self.p.fill(x, y, side, side, side * 0.29, bg);
        let name = profiles::display_name(app);
        self.p
            .text(&initial(&name), x, y, side, side, Size::Button, fg, Align::Center);
    }

    /// The app icon, blue when auto mode is on, gray when off. / Biểu tượng ứng dụng, xanh khi bật tự động, xám khi tắt.
    fn badge(&self, x: f32, y: f32, side: f32, on: bool) {
        let size = (side * self.p.scale).round() as i32;
        self.p.image(x, y, &icon::render(size, on));
    }

    /// On/off switch, right edge at `right`, centred on `cy`. / Công tắc, canh phải tại `right`, giữa dòng tại `cy`.
    fn toggle(&mut self, right: f32, cy: f32, on: bool, action: Action) {
        let (w, h) = (40.0, 22.0);
        let (x, y) = (right - w, cy - h / 2.0);
        let b = self.register(x - 8.0, y - 9.0, w + 16.0, h + 18.0, action);
        let c = self.p.colors;
        if b.focus {
            self.focus_ring(x, y, w, h, 11.0, c.surface2);
        }
        if on {
            self.p
                .fill(x, y, w, h, 11.0, if b.hover { c.accent_strong } else { c.accent });
            self.p.circle(
                x + w - 11.0,
                cy,
                if b.hover || b.press { 8.0 } else { 7.5 },
                c.on_accent,
            );
        } else {
            let bg = self.hover_bg(&b, c.surface3);
            self.p.fill_border(x, y, w, h, 11.0, bg, c.border_strong);
            self.p
                .circle(x + 11.0, cy, if b.hover || b.press { 7.0 } else { 6.5 }, c.text3);
        }
    }

    /// Group of buttons choosing one value, right edge at `right`. / Nhóm nút chọn một giá trị, canh phải tại `right`.
    fn segmented(&mut self, right: f32, cy: f32, items: &[(&str, bool, Action)], min_w: f32) {
        let c = self.p.colors;
        let widths: Vec<f32> = items
            .iter()
            .map(|it| (self.p.text_width(it.0, Size::Button) + 24.0).max(min_w))
            .collect();
        let total: f32 = widths.iter().sum::<f32>() + 6.0;
        let (x, y, h) = (right - total, cy - 16.0, 32.0);
        self.p.fill_border(x, y, total, h, 16.0, c.surface3, c.border);
        let mut sx = x + 3.0;
        for (it, w) in items.iter().zip(widths) {
            let (sy, sh) = (y + 3.0, h - 6.0);
            let b = self.register(sx, sy, w, sh, it.2.clone());
            if b.focus {
                self.focus_ring(sx, sy, w, sh, 13.0, c.surface3);
            }
            if it.1 {
                self.selected_ring(sx, sy, w, sh, 13.0, c.surface, b.hover);
            } else if b.hover {
                let bg = self.hover_bg(&b, c.surface3);
                self.p.fill(sx, sy, w, sh, 13.0, bg);
            }
            self.p.text(
                it.0,
                sx,
                sy,
                w,
                sh,
                Size::Button,
                if it.1 { c.text } else { c.text2 },
                Align::Center,
            );
            sx += w;
        }
    }

    /// Width that fits a pill button. / Bề rộng vừa đủ của một nút viên thuốc.
    fn button_width(&self, label: &str, h: f32, tile: bool) -> f32 {
        let lead = if tile { 4.0 + (h - 8.0) + 8.0 } else { 16.0 };
        lead + self.p.text_width(label, Size::Button) + 16.0
    }

    /// Pill button with text, optionally an icon tile in front. / Nút viên thuốc có chữ, tuỳ chọn ô biểu tượng ở đầu.
    fn button(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        tile: Option<IconTile>,
        outer_bg: Color,
        action: Action,
    ) {
        let c = self.p.colors;
        let b = self.register(x, y, w, h, action);
        if b.focus {
            self.focus_ring(x, y, w, h, h / 2.0, outer_bg);
        }
        let bg = self.hover_bg(&b, c.surface3);
        self.p.fill_border(x, y, w, h, h / 2.0, bg, c.border_strong);
        match tile {
            Some(tile) => {
                let side = h - 8.0;
                self.icon_tile(x + 4.0, y + 4.0, side, tile);
                self.p.text(
                    label,
                    x + side + 12.0,
                    y,
                    w - side - 18.0,
                    h,
                    Size::Button,
                    c.text,
                    Align::Left,
                );
            }
            None => self
                .p
                .text(label, x, y, w, h, Size::Button, c.text, Align::Center),
        }
    }

    /// Button that opens a menu: text on the left, arrow on the right. / Nút mở menu chọn: chữ bên trái, mũi tên bên phải.
    fn select(&mut self, x: f32, y: f32, w: f32, h: f32, label: &str, action: Action) {
        let c = self.p.colors;
        let b = self.register(x, y, w, h, action);
        if b.focus {
            self.focus_ring(x, y, w, h, h / 2.0, c.surface2);
        }
        let bg = self.hover_bg(&b, c.surface3);
        self.p.fill_border(x, y, w, h, h / 2.0, bg, c.border_strong);
        self.p
            .text(label, x + 12.0, y, w - 34.0, h, Size::Small, c.text, Align::Left);
        self.p.text(
            "\u{E70D}",
            x + w - 25.0,
            y + 1.0,
            16.0,
            h,
            Size::GlyphSmall,
            c.text3,
            Align::Center,
        );
    }

    /// Settings row: icon tile, name, description on the left; the caller draws the control on the right.
    /// Một dòng cài đặt: ô biểu tượng, tên, mô tả bên trái; phần điều khiển do nơi gọi vẽ bên phải.
    fn row(&self, y: f32, h: f32, tile: Option<IconTile>, name: &str, desc: Option<&str>, text_w: f32) {
        let c = self.p.colors;
        let x = match tile {
            Some(tile) => {
                self.icon_tile(X0 + 12.0, y + h / 2.0 - 14.0, 28.0, tile);
                X0 + 50.0
            }
            None => X0 + 16.0,
        };
        match desc {
            Some(desc) => {
                self.p
                    .text(name, x, y + h / 2.0 - 19.0, text_w, 20.0, Size::Item, c.text, Align::Left);
                self.p.text(
                    desc,
                    x,
                    y + h / 2.0 + 1.0,
                    text_w,
                    16.0,
                    Size::Small,
                    c.text2,
                    Align::Left,
                );
            }
            None => self
                .p
                .text(name, x, y, text_w, h, Size::Item, c.text, Align::Left),
        }
    }

    /// Thin rule between two rows of a card. / Đường kẻ mảnh ngăn hai dòng trong một thẻ.
    fn row_rule(&self, y: f32) {
        self.p.rule(X0 + 12.0, y, W0 - 24.0, self.p.colors.border);
    }

    /// Room left for the name and description of a row whose control is `control_w` wide.
    /// Chỗ còn lại cho tên và mô tả của một dòng có phần điều khiển rộng `control_w`.
    fn text_room(control_w: f32) -> f32 {
        W0 - 50.0 - 12.0 - control_w - 16.0
    }

    /// The text, shortened with an ellipsis when it is wider than `w`. / Dòng chữ, rút gọn bằng dấu ba chấm khi rộng hơn `w`.
    fn shorten(&self, text: &str, size: Size, w: f32) -> String {
        if self.p.text_width(text, size) <= w {
            return text.to_string();
        }
        let mut s: Vec<char> = text.chars().take(200).collect();
        while s.pop().is_some() {
            let short = format!("{}…", s.iter().collect::<String>().trim_end());
            if self.p.text_width(&short, size) <= w {
                return short;
            }
        }
        String::new()
    }

    /// Small round button with one glyph. / Nút tròn nhỏ chỉ có một biểu tượng.
    fn round_button(&mut self, x: f32, y: f32, glyph: &str, action: Action) {
        let c = self.p.colors;
        let b = self.register(x, y, 24.0, 24.0, action);
        if b.focus {
            self.focus_ring(x, y, 24.0, 24.0, 12.0, c.surface2);
        }
        if b.hover {
            let bg = self.hover_bg(&b, c.surface3);
            self.p.fill(x, y, 24.0, 24.0, 12.0, bg);
        }
        self.p.text(glyph, x, y, 24.0, 24.0, Size::GlyphSmall, c.text2, Align::Center);
    }

    fn segmented_width(&self, items: &[&str], min_w: f32) -> f32 {
        items
            .iter()
            .map(|s| (self.p.text_width(s, Size::Button) + 24.0).max(min_w))
            .sum::<f32>()
            + 6.0
    }
}

/// Sidebar: name block, six tabs, the auto-arrange switch at the bottom.
/// Thanh bên: khối tên, sáu tab, công tắc tự động sắp xếp ở đáy.
fn sidebar(u: &mut Ui, d: &UiData) {
    let c = u.p.colors;
    let (x, y, w, h) = (OUTER, OUTER, SIDE_W, SIDE_H);
    u.glass(x, y, w, h, 16.0);
    u.badge(x + 12.0, y + 12.0, 32.0, true);
    // The name in the large size when it fits, else one size down. / Tên ở cỡ lớn nếu vừa, không thì nhỏ hơn một bậc.
    let name_size = if u.p.text_width(app_name(), Size::Large) <= w - 64.0 {
        Size::Large
    } else {
        Size::Item
    };
    u.p.text(app_name(), x + 54.0, y + 10.0, w - 62.0, 20.0, name_size, c.text, Align::Left);
    let version = format!("{} {}", t("Version", "Phiên bản"), env!("CARGO_PKG_VERSION"));
    u.p.text(&version, x + 54.0, y + 30.0, w - 62.0, 16.0, Size::Small, c.text3, Align::Left);

    let tabs = [
        ("\u{E80F}", t("Overview", "Tổng quan"), Page::Overview, Tone::Blue),
        ("\u{E80A}", t("Layout", "Bố cục"), Page::Layout, Tone::Purple),
        ("\u{E7F4}", t("Displays", "Màn hình"), Page::Screens, Tone::Sky),
        ("\u{E71D}", t("Apps", "Ứng dụng"), Page::Apps, Tone::Green),
        ("\u{E765}", t("Shortcuts", "Phím tắt"), Page::Keys, Tone::Pink),
        ("\u{E946}", t("About", "Giới thiệu"), Page::About, Tone::Amber),
    ];
    let (tx, tw, th) = (x + 10.0, w - 20.0, 36.0);
    let mut ty = y + 60.0;
    for (glyph, name, page, tone) in tabs {
        let b = u.register(tx, ty, tw, th, Action::Page(page));
        let selected = u.st.page == page;
        if b.focus {
            u.focus_ring(tx, ty, tw, th, 18.0, c.surface);
        }
        if selected {
            u.selected_ring(tx, ty, tw, th, 18.0, c.surface2, b.hover);
        } else if b.hover {
            let bg = u.hover_bg(&b, c.surface);
            u.p.fill(tx, ty, tw, th, 18.0, bg);
        }
        u.icon_tile(tx + 6.0, ty + 6.0, 24.0, (tone, glyph, Size::GlyphSmall));
        u.p.text(
            name,
            tx + 40.0,
            ty,
            tw - 48.0,
            th,
            Size::Item,
            if selected { c.text } else { c.text2 },
            Align::Left,
        );
        ty += th + 4.0;
    }

    // Auto-arrange switch: always at the bottom, on every page. / Công tắc tự động: luôn ở đáy, trang nào cũng có.
    let bh = 56.0;
    let by = y + h - 10.0 - bh;
    let on = d.cfg.auto;
    let b = u.register(tx, by, tw, bh, Action::ToggleAuto);
    if b.focus {
        u.focus_ring(tx, by, tw, bh, 14.0, c.surface);
    }
    if on {
        u.selected_ring(tx, by, tw, bh, 14.0, c.surface2, b.hover);
    } else {
        let bg = u.hover_bg(&b, c.surface2);
        u.p.fill_border(tx, by, tw, bh, 14.0, bg, c.border_strong);
    }
    u.badge(tx + 10.0, by + 12.0, 32.0, on);
    u.p.text(
        t("Auto arrange", "Tự động sắp xếp"),
        tx + 50.0,
        by + 9.0,
        tw - 56.0,
        20.0,
        Size::Button,
        c.text,
        Align::Left,
    );
    let mut state = if on { t("On", "Bật") } else { t("Off", "Tắt") }.to_string();
    if let Some(k) = Command::ToggleAuto.key(&d.cfg) {
        state.push_str(&format!(" · {k}"));
    }
    u.p.text_cut(&state, tx + 50.0, by + 29.0, tw - 56.0, 16.0, Size::Small, c.text3, Align::Left);
}

/// Miniature of the monitor with the cells the arranger would use.
/// Hình thu nhỏ của màn hình với các ô bộ xếp sẽ dùng.
fn draw_preview(u: &Ui, pv: Option<&Preview>, x: f32, y: f32, w: f32, h: f32) {
    let c = u.p.colors;
    let area = pv.map(|p| p.area).unwrap_or(Rect::new(0, 0, 1920, 1040));
    let (aw, ah) = (area.w.max(1) as f32, area.h.max(1) as f32);
    // Room for the bezel and the stand. / Chừa chỗ cho viền và chân màn hình.
    let s = ((w - 12.0) / aw).min((h - 22.0) / ah);
    let (mw, mh) = (aw * s, ah * s);
    let (mx, my) = (x + 6.0 + (w - 12.0 - mw) / 2.0, y + 6.0 + (h - 22.0 - mh) / 2.0);
    u.p.fill_border(mx - 6.0, my - 6.0, mw + 12.0, mh + 12.0, 10.0, c.surface3, c.border_strong);
    u.p.fill(mx, my, mw, mh, 4.0, mix(c.surface3, c.bg, 0.6));
    u.p.fill(mx + mw / 2.0 - 8.0, my + mh + 6.0, 16.0, 6.0, 0.0, c.border_strong);
    u.p.fill(mx + mw / 2.0 - 36.0, my + mh + 12.0, 72.0, 4.0, 2.0, c.border_strong);

    let cells = pv.map(|p| p.cells.as_slice()).unwrap_or(&[]);
    if cells.is_empty() {
        u.p.text(
            t("No window to arrange on this monitor", "Màn hình này chưa có cửa sổ nào để xếp"),
            mx,
            my,
            mw,
            mh,
            Size::Small,
            c.text3,
            Align::Center,
        );
        return;
    }
    for cell in cells {
        let r = cell.rect;
        let inset = 1.5;
        let cx = mx + (r.x - area.x) as f32 * s + inset;
        let cy = my + (r.y - area.y) as f32 * s + inset;
        let cw = r.w as f32 * s - 2.0 * inset;
        let ch = r.h as f32 * s - 2.0 * inset;
        if cw <= 2.0 || ch <= 2.0 {
            continue;
        }
        let (bg, fg) = c.tile(tone_of(cell.kind));
        if cell.active {
            u.p.fill(cx - 2.0, cy - 2.0, cw + 4.0, ch + 4.0, 7.0, c.accent);
        }
        u.p.fill_border(cx, cy, cw, ch, 5.0, bg, mix(bg, fg, 0.35));
        if cw < 24.0 {
            continue;
        }
        let two = cell.count > 1 && ch >= 40.0;
        let ty = if two { cy + ch / 2.0 - 17.0 } else { cy + ch / 2.0 - 9.0 };
        u.p.text_cut(&cell.label, cx + 4.0, ty, cw - 8.0, 18.0, Size::Tiny, fg, Align::Center);
        if two {
            let more = format!("+{} {}", cell.count - 1, t("more", "cửa sổ nữa"));
            u.p.text_cut(&more, cx + 4.0, ty + 17.0, cw - 8.0, 16.0, Size::Tiny, mix(fg, bg, 0.3), Align::Center);
        }
    }
}

/// Window count and shape of the previewed layout. / Số cửa sổ và kiểu chia của bố cục xem trước.
fn preview_info(d: &UiData) -> String {
    match &d.preview {
        Some(p) if p.windows > 0 => format!(
            "{} {} · {}",
            p.windows,
            t("windows", "cửa sổ"),
            shape_name(&p.shape, p.sides)
        ),
        _ => t("Nothing to arrange yet", "Chưa có gì để xếp").to_string(),
    }
}

fn page_overview(u: &mut Ui, d: &UiData) {
    let c = u.p.colors;
    let cfg = &d.cfg;

    // Layout preview with the everyday commands. / Xem trước bố cục kèm các lệnh dùng hằng ngày.
    let (y, h) = (Y0, PREVIEW_H);
    u.card(X0, y, W0, h);
    u.icon_tile(X0 + 12.0, y + 10.0, 28.0, (Tone::Blue, "\u{E7F4}", Size::GlyphSmall));
    let title = t("Layout of the current monitor", "Bố cục màn hình đang dùng");
    let title_w = u.p.text_width(title, Size::Item) + 4.0;
    u.p.text(title, X0 + 50.0, y + 10.0, title_w, 28.0, Size::Item, c.text, Align::Left);
    let mut info = preview_info(d);
    if let Some(desk) = &d.desktop {
        info = format!("{} · {info}", desk.label());
    }
    let info_x = X0 + 50.0 + title_w + 12.0;
    u.p.text_cut(&info, info_x, y + 10.0, X0 + W0 - 16.0 - info_x, 28.0, Size::Small, c.text3, Align::Right);

    let (bx, bw) = (X0 + W0 - 16.0 - BUTTONS_W, BUTTONS_W);
    draw_preview(u, d.preview.as_ref(), X0 + 16.0, y + 50.0, bx - 16.0 - (X0 + 16.0), h - 62.0);

    let buttons = [
        ("\u{E80A}", t("Arrange this monitor", "Sắp xếp màn hình này"), Tone::Blue, Action::ArrangeHere),
        ("\u{E7F4}", t("Arrange every monitor", "Sắp xếp mọi màn hình"), Tone::Sky, Action::ArrangeAll),
        ("\u{E8AB}", t("Another layout", "Kiểu chia khác"), Tone::Purple, Action::NextLayout),
        ("\u{E740}", t("Reset the ratios", "Đặt lại tỉ lệ"), Tone::Green, Action::Equalize),
        ("\u{E7A7}", t("Undo", "Hoàn tác"), Tone::Gray, Action::Undo),
    ];
    let mut by = y + 50.0;
    for (glyph, label, tone, action) in buttons {
        u.button(bx, by, bw, 34.0, label, Some((tone, glyph, Size::GlyphSmall)), c.surface2, action);
        by += 40.0;
    }
    // What dragging does depends on the options. / Kéo cửa sổ có tác dụng gì là tuỳ lựa chọn.
    let tips = [
        if cfg.auto {
            t("Drag an edge: the ratio is kept", "Kéo cạnh: nhớ tỉ lệ mới")
        } else {
            t("Drag an edge, then arrange", "Kéo cạnh rồi Sắp xếp: nhớ tỉ lệ")
        },
        if cfg.auto {
            t("Drop on another cell: swap", "Thả vào ô khác: đổi chỗ")
        } else if cfg.keep_position {
            t("Move, then arrange: swap", "Đổi chỗ: kéo rồi Sắp xếp")
        } else {
            t("Drag to swap needs auto arrange", "Kéo để đổi chỗ: cần bật tự động")
        },
    ];
    for (i, tip) in tips.iter().enumerate() {
        let ty = by + 2.0 + i as f32 * 20.0;
        u.p.circle(bx + 6.0, ty + 10.0, 2.0, c.text3);
        u.p.text(tip, bx + 14.0, ty, bw - 14.0, 20.0, Size::Small, c.text2, Align::Left);
    }

    let label = format!("{}: {}", t("Not arranged", "Không được xếp"), d.skipped.len());
    u.button(bx, y + h - 40.0, bw, 28.0, &label, None, c.surface2, Action::ShowSkipped(true));

    // Main choices. / Các lựa chọn chính.
    let y = Y0 + PREVIEW_H + GAP;
    u.card(X0, y, W0, ROW * 3.0);
    let gaps = ["0", "4", "8", "16"];
    let gap_w = u.segmented_width(&gaps, 52.0);
    u.row(
        y,
        ROW,
        Some((Tone::Sky, "\u{E740}", Size::GlyphSmall)),
        t("Gap between windows", "Khoảng cách giữa cửa sổ"),
        Some(t("Pixels around every window", "Số điểm ảnh quanh mỗi cửa sổ")),
        Ui::text_room(gap_w),
    );
    let items: Vec<(&str, bool, Action)> = gaps
        .iter()
        .map(|g| {
            let v: i32 = g.parse().unwrap_or(0);
            (*g, cfg.gap == v, Action::Gap(v))
        })
        .collect();
    u.segmented(X0 + W0 - 12.0, y + ROW / 2.0, &items, 52.0);
    u.row_rule(y + ROW);

    let langs = [
        (t("Windows", "Theo Windows"), Lang::Auto),
        ("English", Lang::En),
        ("Tiếng Việt", Lang::Vi),
    ];
    let lang_w = u.segmented_width(&langs.map(|l| l.0), 76.0);
    u.row(
        y + ROW,
        ROW,
        Some((Tone::Green, "\u{E774}", Size::GlyphSmall)),
        "Language / Ngôn ngữ",
        Some(t("Menu, notifications and this window", "Menu, thông báo và cửa sổ này")),
        Ui::text_room(lang_w),
    );
    let items: Vec<(&str, bool, Action)> = langs
        .iter()
        .map(|(name, l)| (*name, cfg.language == *l, Action::Language(*l)))
        .collect();
    u.segmented(X0 + W0 - 12.0, y + ROW * 1.5, &items, 76.0);
    u.row_rule(y + ROW * 2.0);

    u.row(
        y + ROW * 2.0,
        ROW,
        Some((Tone::Amber, "\u{E768}", Size::GlyphSmall)),
        t("Start with Windows", "Khởi động cùng Windows"),
        Some(t("Waits in the tray after you sign in", "Chạy sẵn ở khay hệ thống sau khi đăng nhập")),
        Ui::text_room(56.0),
    );
    u.toggle(X0 + W0 - 16.0, y + ROW * 2.5, d.autostart, Action::Autostart);
}

fn page_layout(u: &mut Ui, d: &UiData) {
    let c = u.p.colors;
    let cfg = &d.cfg;

    let mut y = Y0;
    u.card(X0, y, W0, ROW * 3.0);
    let style = cfg.style();
    let styles = [
        (t("By app", "Theo ứng dụng"), Style::ByApp),
        (t("Even cells", "Ô đều nhau"), Style::Even),
        (t("Fixed", "Cố định"), Style::Fixed),
    ];
    let style_w = u.segmented_width(&styles.map(|s| s.0), 76.0);
    u.row(
        y,
        ROW,
        Some((Tone::Purple, "\u{E80A}", Size::GlyphSmall)),
        t("How to split the screen", "Cách chia ô"),
        Some(match style {
            Style::ByApp => t("Design and code get more room", "Thiết kế, soạn mã được ô rộng"),
            Style::Even => t("Layout by app, equal cells", "Kiểu chia theo ứng dụng"),
            Style::Fixed => t("One layout per window count", "Mỗi số cửa sổ một kiểu chia"),
        }),
        Ui::text_room(style_w),
    );
    let items: Vec<(&str, bool, Action)> = styles
        .iter()
        .map(|(name, s)| (*name, style == *s, Action::Style(*s)))
        .collect();
    u.segmented(X0 + W0 - 12.0, y + ROW / 2.0, &items, 76.0);
    let switches = [
        (
            Tone::Green,
            "\u{E81C}",
            t("Keep windows where they are", "Giữ chỗ quen của cửa sổ"),
            t(
                "Each window takes the nearest cell; a new window takes the free one",
                "Mỗi cửa sổ vào ô gần chỗ đang đứng; cửa sổ mới nhận ô còn trống",
            ),
            cfg.keep_position,
            Action::KeepPosition,
        ),
        (
            Tone::Amber,
            "\u{E8A7}",
            t("Leave small tools alone", "Để yên tiện ích nhỏ"),
            t(
                "Calculator, dialogs and windows without a maximize button",
                "Máy tính, hộp thoại và cửa sổ không có nút phóng to",
            ),
            cfg.skip_small,
            Action::SkipSmall,
        ),
    ];
    for (i, (tone, glyph, name, desc, on, action)) in switches.into_iter().enumerate() {
        let ry = y + ROW * (i as f32 + 1.0);
        u.row_rule(ry);
        u.row(ry, ROW, Some((tone, glyph, Size::GlyphSmall)), name, Some(desc), Ui::text_room(56.0));
        u.toggle(X0 + W0 - 16.0, ry + ROW / 2.0, on, action);
    }

    y += ROW * 3.0 + GAP;
    u.card(X0, y, W0, ROW * 2.0);
    let all = t("All", "Tất cả");
    let auto = t("Auto", "Tự động");
    let counts: [(&str, usize); 5] = [(auto, 0), ("3", 3), ("4", 4), ("6", 6), (all, 99)];
    let count_w = u.segmented_width(&counts.map(|c| c.0), 52.0);
    u.row(
        y,
        ROW,
        Some((Tone::Pink, "\u{E8A9}", Size::GlyphSmall)),
        t("Windows side by side", "Số cửa sổ xếp cạnh nhau"),
        Some(t("Any more share the last cell", "Cửa sổ dư dùng chung ô cuối")),
        Ui::text_room(count_w),
    );
    let items: Vec<(&str, bool, Action)> = counts
        .iter()
        .map(|(name, n)| (*name, cfg.max_tiles == *n, Action::MaxTiles(*n)))
        .collect();
    u.segmented(X0 + W0 - 12.0, y + ROW / 2.0, &items, 52.0);
    u.row_rule(y + ROW);
    let learned = format!(
        "{} {} · {} {} · {} {}",
        cfg.weights.len(),
        t("ratios", "tỉ lệ"),
        cfg.mins.len(),
        t("minimum sizes", "cỡ tối thiểu"),
        cfg.shapes.len(),
        t("chosen layouts", "kiểu chia đã chọn"),
    );
    let label = t("Forget", "Xoá");
    let bw = u.button_width(label, 28.0, false).max(88.0);
    u.row(
        y + ROW,
        ROW,
        Some((Tone::Gray, "\u{E74D}", Size::GlyphSmall)),
        t("Forget what was learned", "Quên những gì đã học"),
        Some(&learned),
        Ui::text_room(bw),
    );
    u.button(X0 + W0 - 12.0 - bw, y + ROW + 10.0, bw, 28.0, label, None, c.surface2, Action::Forget);

    y += ROW * 2.0 + GAP;
    let h = Y0 + H0 - y;
    u.card(X0, y, W0, h);
    // The result of the choices above, right next to them. / Kết quả của các lựa chọn trên, ngay bên cạnh.
    let pw = 312.0;
    draw_preview(u, d.preview.as_ref(), X0 + 8.0, y + 10.0, pw, h - 18.0);
    let (tx, tw) = (X0 + pw + 24.0, W0 - pw - 40.0);
    u.p.text(
        t("Result if you arrange now", "Kết quả nếu sắp xếp ngay"),
        tx,
        y + 12.0,
        tw,
        24.0,
        Size::Item,
        c.text,
        Align::Left,
    );
    u.p.text_cut(&preview_info(d), tx, y + 36.0, tw, 18.0, Size::Small, c.text3, Align::Left);
    let tips = [
        if cfg.auto {
            t("Changes apply at once", "Đổi lựa chọn là xếp lại ngay")
        } else {
            t("Arranged monitors follow at once", "Màn hình đã xếp sẽ đổi theo ngay")
        },
        if cfg.auto {
            t("Drag an edge: the ratio is kept", "Kéo cạnh cửa sổ: nhớ tỉ lệ mới")
        } else {
            t("Drag an edge, then arrange: kept", "Kéo cạnh rồi Sắp xếp: nhớ tỉ lệ")
        },
        t("Another layout: the choice is kept", "Kiểu chia khác: nhớ kiểu đã chọn"),
        t("Minimum sizes of apps are learned", "Tự học cỡ nhỏ nhất của ứng dụng"),
    ];
    for (i, tip) in tips.iter().enumerate() {
        let ty = y + 66.0 + i as f32 * 24.0;
        u.p.circle(tx + 6.0, ty + 12.0, 2.0, c.text3);
        u.p.text(tip, tx + 16.0, ty, tw - 16.0, 24.0, Size::Small, c.text2, Align::Left);
    }
}

/// Map of every monitor, each with the cells the arranger would use.
/// Sơ đồ mọi màn hình, mỗi màn hình kèm các ô bộ xếp sẽ dùng.
fn draw_screens(u: &Ui, d: &UiData, x: f32, y: f32, w: f32, h: f32) {
    let c = u.p.colors;
    let list = &d.screens;
    if list.is_empty() {
        u.p.text(t("No monitor found", "Không thấy màn hình nào"), x, y, w, h, Size::Small, c.text3, Align::Center);
        return;
    }
    let left = list.iter().map(|s| s.area.x).min().unwrap_or(0);
    let top = list.iter().map(|s| s.area.y).min().unwrap_or(0);
    let right = list.iter().map(|s| s.area.right()).max().unwrap_or(1);
    let bottom = list.iter().map(|s| s.area.bottom()).max().unwrap_or(1);
    let (bw, bh) = ((right - left).max(1) as f32, (bottom - top).max(1) as f32);
    let k = (w / bw).min(h / bh);
    let (ox, oy) = (x + (w - bw * k) / 2.0, y + (h - bh * k) / 2.0);
    for (i, s) in list.iter().enumerate() {
        let a = s.area;
        // A little room between monitors that touch. / Chừa khe nhỏ giữa các màn hình kề nhau.
        let (sx, sy) = (ox + (a.x - left) as f32 * k + 3.0, oy + (a.y - top) as f32 * k + 3.0);
        let (sw, sh) = (a.w as f32 * k - 6.0, a.h as f32 * k - 6.0);
        if sw < 20.0 || sh < 16.0 {
            continue;
        }
        let current = i == d.current_screen;
        if current {
            u.selected_ring(sx, sy, sw, sh, 8.0, c.surface3, false);
        } else {
            u.p.fill_border(sx, sy, sw, sh, 8.0, c.surface3, c.border_strong);
        }
        let (ix, iy, iw, ih) = (sx + 4.0, sy + 4.0, sw - 8.0, sh - 8.0);
        u.p.fill(ix, iy, iw, ih, 5.0, mix(c.surface3, c.bg, 0.6));
        let kx = iw / a.w.max(1) as f32;
        let ky = ih / a.h.max(1) as f32;
        for cell in &s.cells {
            let r = cell.rect;
            let cx = ix + (r.x - a.x) as f32 * kx + 1.0;
            let cy = iy + (r.y - a.y) as f32 * ky + 1.0;
            let (cw, ch) = (r.w as f32 * kx - 2.0, r.h as f32 * ky - 2.0);
            if cw <= 2.0 || ch <= 2.0 {
                continue;
            }
            let (bg, fg) = c.tile(tone_of(cell.kind));
            u.p.fill_border(cx, cy, cw, ch, 3.0, bg, mix(bg, fg, 0.35));
            if cw >= 40.0 && ch >= 18.0 {
                u.p.text_cut(&cell.label, cx + 2.0, cy, cw - 4.0, ch.min(30.0), Size::Tiny, fg, Align::Center);
            }
        }
        // Number, main monitor, window count. / Số thứ tự, màn hình chính, số cửa sổ.
        let mut label = format!("{}", i + 1);
        if s.primary {
            label.push_str(t(" · main", " · chính"));
        }
        label.push_str(&format!(" · {} {}", s.windows, t("windows", "cửa sổ")));
        let lw = (u.p.text_width(&label, Size::Tiny) + 16.0).min(sw - 8.0);
        let (lx, ly) = (sx + (sw - lw) / 2.0, sy + sh - 26.0);
        u.p.fill_border(lx, ly, lw, 20.0, 10.0, c.surface2, c.border_strong);
        u.p.text_cut(&label, lx + 4.0, ly, lw - 8.0, 20.0, Size::Tiny, if current { c.text } else { c.text2 }, Align::Center);
    }
}

fn page_screens(u: &mut Ui, d: &UiData) {
    let c = u.p.colors;
    let cfg = &d.cfg;

    // Every monitor and the virtual desktop. / Mọi màn hình và desktop ảo.
    let mut y = Y0;
    u.card(X0, y, W0, MAP_H);
    u.icon_tile(X0 + 12.0, y + 10.0, 28.0, (Tone::Sky, "\u{E7F4}", Size::GlyphSmall));
    let title = t("Monitors and desktops", "Màn hình và desktop");
    let title_w = u.p.text_width(title, Size::Item) + 4.0;
    u.p.text(title, X0 + 50.0, y + 10.0, title_w, 28.0, Size::Item, c.text, Align::Left);
    let info = match &d.desktop {
        Some(desk) => format!(
            "{} · {}",
            desk.label(),
            t("each desktop keeps its own layout", "mỗi desktop giữ bố cục riêng")
        ),
        None => t("Each virtual desktop keeps its own layout", "Mỗi desktop ảo giữ bố cục riêng").to_string(),
    };
    let info_x = X0 + 50.0 + title_w + 12.0;
    u.p.text_cut(&info, info_x, y + 10.0, X0 + W0 - 16.0 - info_x, 28.0, Size::Small, c.text3, Align::Right);
    draw_screens(u, d, X0 + 16.0, y + 48.0, W0 - 32.0, MAP_H - 58.0);

    // Spreading windows over the monitors. / Dàn cửa sổ ra các màn hình.
    y += MAP_H + GAP;
    u.card(X0, y, W0, ROW);
    u.row(
        y,
        ROW,
        Some((Tone::Blue, "\u{E8A9}", Size::GlyphSmall)),
        t("Spread windows over the monitors", "Dàn cửa sổ sang màn hình còn chỗ"),
        Some(t(
            "When arranging every monitor, windows sharing a cell move to one with room",
            "Khi sắp xếp mọi màn hình, cửa sổ phải chung ô được chuyển sang nơi còn chỗ",
        )),
        Ui::text_room(56.0),
    );
    u.toggle(X0 + W0 - 16.0, y + ROW / 2.0, cfg.spread, Action::Spread);

    // Windows too big, too small or lost. / Cửa sổ quá to, quá nhỏ hoặc bị lạc.
    y += ROW + GAP;
    u.card(X0, y, W0, ROW * 3.0);
    let label = t("Bring back", "Đưa về giữa");
    let bw = u.button_width(label, 28.0, false).max(108.0);
    // Name the window the button would take. / Nêu rõ nút này sẽ đưa cửa sổ nào.
    let which = match &d.back {
        Some((app, title)) => window_name(app, title),
        None => t("no window used yet", "chưa có cửa sổ nào vừa dùng").to_string(),
    };
    let which = with_key(cfg, Command::BringBack, &which);
    let which = u.shorten(&which, Size::Small, Ui::text_room(bw) - 2.0);
    u.row(
        y,
        ROW,
        Some((Tone::Amber, "\u{E73F}", Size::GlyphSmall)),
        t("Bring the last window to the middle", "Đưa cửa sổ vừa dùng về giữa"),
        Some(&which),
        Ui::text_room(bw),
    );
    u.button(X0 + W0 - 12.0 - bw, y + 10.0, bw, 28.0, label, None, c.surface2, Action::BringBack);
    u.row_rule(y + ROW);

    // A value typed into the settings file is shown too. / Giá trị ghi tay trong tệp cài đặt cũng hiện ra.
    let mut parts = vec![75u8, 60, 44];
    if !parts.contains(&cfg.rescue_pct) {
        parts.push(cfg.rescue_pct);
    }
    let parts: Vec<(String, u8)> = parts.into_iter().map(|p| (format!("{p}%"), p)).collect();
    let part_w = u.segmented_width(&parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), 52.0);
    u.row(
        y + ROW,
        ROW,
        Some((Tone::Purple, "\u{E740}", Size::GlyphSmall)),
        t("Largest size when brought back", "Cỡ lớn nhất khi đưa về giữa"),
        Some(t(
            "Share of the screen · a handy size is kept as it is",
            "Phần diện tích màn hình · cỡ đang vừa thì giữ nguyên",
        )),
        Ui::text_room(part_w),
    );
    let items: Vec<(&str, bool, Action)> = parts
        .iter()
        .map(|(name, n)| (name.as_str(), cfg.rescue_pct == *n, Action::RescuePct(*n)))
        .collect();
    u.segmented(X0 + W0 - 12.0, y + ROW * 1.5, &items, 52.0);
    u.row_rule(y + ROW * 2.0);

    u.row(
        y + ROW * 2.0,
        ROW,
        Some((Tone::Green, "\u{E7BA}", Size::GlyphSmall)),
        t("Rescue windows you cannot see", "Tự cứu cửa sổ bị khuất"),
        Some(t(
            "A window that comes up outside the screen or bigger than it is brought back",
            "Cửa sổ bật lên mà lạc ra ngoài hoặc to hơn màn hình được đưa về giữa",
        )),
        Ui::text_room(56.0),
    );
    u.toggle(X0 + W0 - 16.0, y + ROW * 2.5, cfg.rescue_new, Action::RescueNew);
}

/// Apps page: the roles of the apps, or the windows that are not arranged.
/// Trang Ứng dụng: vai trò của các ứng dụng, hoặc các cửa sổ không được xếp.
fn page_apps(u: &mut Ui, d: &UiData) -> (f32, Option<ScrollBar>) {
    let c = u.p.colors;
    let cfg = &d.cfg;
    let skipped = format!("{} ({})", t("Not arranged", "Không được xếp"), d.skipped.len());
    let views = [t("Roles of apps", "Vai trò ứng dụng"), skipped.as_str()];
    let width = u.segmented_width(&views, 120.0);
    let items = [
        (views[0], !u.st.skipped, Action::ShowSkipped(false)),
        (views[1], u.st.skipped, Action::ShowSkipped(true)),
    ];
    u.segmented(X0 + width, Y0 + 16.0, &items, 120.0);
    let legend = if u.st.skipped {
        t(
            "Windows on screen that are not in the layout right now, and why",
            "Các cửa sổ đang hiện mà lúc này không nằm trong bố cục, và lý do",
        )
    } else {
        t(
            "Main: the big cell · Side column: narrow strip · Leave alone: never moved",
            "Chính: ô lớn · Cột phụ: dải hẹp bên cạnh · Để yên: không bao giờ di chuyển",
        )
    };
    u.p.text(legend, X0 + 4.0, Y0 + 36.0, W0 - 8.0, 26.0, Size::Small, c.text3, Align::Left);
    if u.st.skipped {
        return skipped_list(u, d);
    }

    let list = d.apps();
    let y = Y0 + LIST_TOP;
    let h = LIST_H;
    u.card(X0, y, W0, h);
    if list.is_empty() {
        u.p.text(
            t("No app window is open.", "Chưa có cửa sổ ứng dụng nào đang mở."),
            X0,
            y,
            W0,
            h,
            Size::Body,
            c.text3,
            Align::Center,
        );
        return (0.0, None);
    }
    let d1 = u.p.px();
    let (top, bottom) = (y + d1, y + h - d1);
    let total = list.len() as f32 * APP_ROW;
    let max_scroll = (total - (bottom - top)).max(0.0);
    let scroll = u.st.scroll.clamp(0.0, max_scroll);
    u.p.clip(X0 + d1, top, W0 - 2.0 * d1, bottom - top);
    u.limit = Some((top, bottom));
    let vi = is_vi();
    for (i, app) in list.iter().enumerate() {
        let ry = top + i as f32 * APP_ROW - scroll;
        if ry + APP_ROW < top || ry > bottom {
            // Out of view, but Tab still gets there. / Đang khuất nhưng Tab vẫn tới được.
            u.tabs.push(Action::RoleMenu(app.clone()));
            if cfg.roles.contains_key(app) {
                u.tabs.push(Action::ClearRole(app.clone()));
            }
            continue;
        }
        let last = d.last_app.as_deref() == Some(app.as_str());
        let (tx, ty, side) = (X0 + 12.0, ry + 9.0, 28.0);
        if last {
            u.p.fill(tx - 3.0, ty - 3.0, side + 6.0, side + 6.0, (side + 6.0) * 0.29, c.accent);
            u.p.fill(tx - 1.5, ty - 1.5, side + 3.0, side + 3.0, (side + 3.0) * 0.29, c.surface2);
        }
        u.app_tile(tx, ty, side, app);
        let x_clear = X0 + W0 - 10.0 - 24.0;
        let x_role = x_clear - 6.0 - 176.0;
        let name_w = x_role - 8.0 - (X0 + 50.0);
        let name = profiles::display_name(app);
        u.p.text_cut(&name, X0 + 50.0, ry + 4.0, name_w, 20.0, Size::Item, c.text, Align::Left);
        let mut sub = format!("{app} · {}", profiles::kind(app).name(vi));
        if last {
            sub.push_str(t(" · last used", " · vừa dùng"));
        } else if d.open.contains(app) {
            sub.push_str(t(" · open", " · đang mở"));
        }
        u.p.text_cut(&sub, X0 + 50.0, ry + 23.0, name_w, 16.0, Size::Small, c.text3, Align::Left);
        u.select(x_role, ry + 9.0, 176.0, 28.0, &role_label(cfg, app), Action::RoleMenu(app.clone()));
        // Clear: back to the default role. Only where the user chose one.
        // Xoá: trở về vai trò mặc định. Chỉ có ở ứng dụng mà người dùng đã chọn vai trò.
        if cfg.roles.contains_key(app) {
            u.round_button(x_clear, ry + 11.0, "\u{E711}", Action::ClearRole(app.clone()));
        }
        if i + 1 < list.len() {
            u.p.rule(X0 + 12.0, ry + APP_ROW - d1, W0 - 24.0, c.border);
        }
    }
    u.limit = None;
    u.p.unclip();
    scroll_bar(u, top, bottom, total, scroll, max_scroll)
}

/// Scroll bar of a list, when it is longer than its card. / Thanh cuộn của một danh sách, khi nó dài hơn thẻ.
fn scroll_bar(u: &mut Ui, top: f32, bottom: f32, total: f32, scroll: f32, max_scroll: f32) -> (f32, Option<ScrollBar>) {
    let c = u.p.colors;
    if max_scroll <= 0.0 {
        return (0.0, None);
    }
    // Thin scroll bar on the right edge, thicker under the mouse. / Thanh cuộn mảnh ở mép phải, dày hơn khi rê chuột.
    let (t0, track) = (top + 10.0, bottom - top - 20.0);
    let len = (track * (bottom - top) / total).max(24.0);
    let at = t0 + (track - len) * scroll / max_scroll;
    let b = u.register(X0 + W0 - 10.0, t0, 10.0, track, Action::Scroll);
    let live = b.hover || u.st.pressed == Some(Action::Scroll);
    let w = if live { 6.0 } else { 3.0 };
    u.p.fill(X0 + W0 - 3.0 - w, at, w, len, w / 2.0, if live { c.text3 } else { c.border_strong });
    let s = u.p.scale;
    let bar = ScrollBar {
        top: t0 * s,
        track: track * s,
        thumb: at * s,
        len: len * s,
    };
    (max_scroll, Some(bar))
}

/// The windows that are not arranged, with the reason and what to do about it.
/// Các cửa sổ không được xếp, kèm lý do và cách xử lý.
fn skipped_list(u: &mut Ui, d: &UiData) -> (f32, Option<ScrollBar>) {
    let c = u.p.colors;
    let cfg = &d.cfg;

    // The window used last. / Cửa sổ vừa dùng.
    let y = Y0 + LIST_TOP;
    u.card(X0, y, W0, ROW);
    let held = d.this.as_ref().is_some_and(|t| t.1);
    let label = if held { t("Arrange again", "Xếp lại") } else { t("Leave alone", "Để yên") };
    let bw = u.button_width(label, 28.0, false).max(108.0);
    let name = match &d.this {
        Some((name, _)) => name.as_str(),
        None => t("no window used yet", "chưa có cửa sổ nào vừa dùng"),
    };
    let name = with_key(cfg, Command::Hold, name);
    let name = u.shorten(&name, Size::Small, Ui::text_room(bw) - 2.0);
    u.row(
        y,
        ROW,
        Some((Tone::Blue, "\u{E718}", Size::GlyphSmall)),
        t("Window used last", "Cửa sổ vừa dùng"),
        Some(&name),
        Ui::text_room(bw),
    );
    if d.this.is_some() {
        u.button(X0 + W0 - 12.0 - bw, y + 10.0, bw, 28.0, label, None, c.surface2, Action::Hold);
    }

    let (y, h) = (y + ROW + GAP, SKIPPED_H);
    u.card(X0, y, W0, h);
    if d.skipped.is_empty() {
        u.p.text(
            t("Every window on screen is arranged.", "Mọi cửa sổ đang hiện đều được xếp."),
            X0,
            y,
            W0,
            h,
            Size::Body,
            c.text3,
            Align::Center,
        );
        return (0.0, None);
    }
    let d1 = u.p.px();
    let (top, bottom) = (y + d1, y + h - d1);
    let total = d.skipped.len() as f32 * APP_ROW;
    let max_scroll = (total - (bottom - top)).max(0.0);
    let scroll = u.st.scroll.clamp(0.0, max_scroll);
    u.p.clip(X0 + d1, top, W0 - 2.0 * d1, bottom - top);
    u.limit = Some((top, bottom));
    for (i, s) in d.skipped.iter().enumerate() {
        let ry = top + i as f32 * APP_ROW - scroll;
        let known = s.app != "?" && !s.app.is_empty();
        let action = match s.why {
            Why::Held | Why::Middle => Some(Action::Release(s.h)),
            Why::Role | Why::Small if known => Some(Action::RoleOf(s.h, s.app.clone())),
            _ => None,
        };
        if ry + APP_ROW < top || ry > bottom {
            u.tabs.extend(action);
            continue;
        }
        u.app_tile(X0 + 12.0, ry + 9.0, 28.0, &s.app);
        let w = 176.0;
        let x = X0 + W0 - 16.0 - w;
        let name_w = if action.is_some() { x - 8.0 - (X0 + 50.0) } else { W0 - 66.0 };
        u.p.text_cut(&s.title, X0 + 50.0, ry + 4.0, name_w, 20.0, Size::Item, c.text, Align::Left);
        let sub = if known {
            format!("{} · {}", profiles::display_name(&s.app), why_text(s.why))
        } else {
            why_text(s.why).to_string()
        };
        u.p.text_cut(&sub, X0 + 50.0, ry + 23.0, name_w, 16.0, Size::Small, c.text3, Align::Left);
        match action {
            Some(a @ Action::Release(_)) => {
                u.button(x, ry + 9.0, w, 28.0, t("Arrange again", "Xếp lại"), None, c.surface2, a)
            }
            Some(a) => u.select(x, ry + 9.0, w, 28.0, &role_label_for(cfg, s), a),
            None => {}
        }
        if i + 1 < d.skipped.len() {
            u.p.rule(X0 + 12.0, ry + APP_ROW - d1, W0 - 24.0, c.border);
        }
    }
    u.limit = None;
    u.p.unclip();
    scroll_bar(u, top, bottom, total, scroll, max_scroll)
}

/// Role button of a window left alone: a small tool shows what it is, not the default of its app.
/// Nút vai trò của một cửa sổ đang để yên: tiện ích nhỏ thì hiện đúng như nó đang bị đối xử.
fn role_label_for(cfg: &Config, s: &Skipped) -> String {
    match s.why {
        Why::Small => format!("{}: {}", t("Auto", "Tự động"), role_name(Role::Float)),
        _ => role_label(cfg, &s.app),
    }
}

/// Shortcuts page: one row per command. / Trang Phím tắt: mỗi lệnh một dòng.
fn page_keys(u: &mut Ui, d: &UiData) {
    let c = u.p.colors;
    let cfg = &d.cfg;
    let y = Y0;
    u.card(X0, y, W0, 9.0 * APP_ROW);
    let icons = [
        (Tone::Blue, "\u{E80A}"),
        (Tone::Sky, "\u{E7F4}"),
        (Tone::Gray, "\u{E7A7}"),
        (Tone::Green, "\u{E768}"),
        (Tone::Green, "\u{E740}"),
        (Tone::Purple, "\u{E8AB}"),
        (Tone::Amber, "\u{E73F}"),
        (Tone::Pink, "\u{E74A}"),
        (Tone::Orange, "\u{E718}"),
    ];
    let w = 208.0;
    let x_back = X0 + W0 - 10.0 - 24.0;
    let x_key = x_back - 6.0 - w;
    for (i, ((cmd, id, _), (tone, glyph))) in Command::ALL.into_iter().zip(icons).enumerate() {
        let ry = y + i as f32 * APP_ROW;
        if i > 0 {
            u.row_rule(ry);
        }
        let waiting = u.st.capture == Some(cmd);
        let taken = d.taken.contains(&cmd) && cmd.key(cfg).is_some() && !waiting;
        let warn = t("used by another program", "đang bị chương trình khác dùng");
        u.row(
            ry,
            APP_ROW,
            Some((tone, glyph, Size::GlyphSmall)),
            cmd.name(),
            taken.then_some(warn),
            x_key - 12.0 - (X0 + 50.0),
        );
        let (kx, ky, kh) = (x_key, ry + 8.0, 30.0);
        let b = u.register(kx, ky, w, kh, Action::Key(cmd));
        if b.focus {
            u.focus_ring(kx, ky, w, kh, 8.0, c.surface2);
        }
        let key = cmd.key_text(cfg);
        let (text, color) = if waiting {
            (t("Press the new keys…", "Bấm phím mới…").to_string(), c.text)
        } else if key.is_empty() {
            (t("No shortcut", "Không dùng phím").to_string(), c.text3)
        } else {
            (key, if taken { c.text3 } else { c.text })
        };
        if waiting {
            u.selected_ring(kx, ky, w, kh, 8.0, c.surface, b.hover);
        } else {
            let bg = u.hover_bg(&b, c.surface3);
            u.p.fill_border(kx, ky, w, kh, 8.0, bg, c.border_strong);
        }
        u.p.text(&text, kx + 6.0, ky, w - 12.0, kh, Size::Key, color, Align::Center);
        // Back to the default, only when it was changed. / Về mặc định, chỉ có khi đã đổi.
        if cfg.keys.contains_key(id) {
            u.round_button(x_back, ry + 11.0, "\u{E7A7}", Action::KeyDefault(cmd));
        }
    }

    let y = y + 9.0 * APP_ROW + GAP;
    let h = Y0 + H0 - y;
    u.card(X0, y, W0, h);
    let label = t("All defaults", "Về mặc định");
    let bw = u.button_width(label, 28.0, false).max(100.0);
    let tips = [
        t("Click a shortcut, then press the new keys", "Bấm vào một ô phím rồi bấm tổ hợp mới"),
        t("Esc: keep the old one · Delete: no shortcut", "Esc: giữ phím cũ · Delete: không dùng phím"),
        t(
            "Win and a key, or two of Ctrl, Alt, Shift and a key",
            "Win kèm một phím, hoặc hai trong Ctrl, Alt, Shift kèm một phím",
        ),
    ];
    for (i, tip) in tips.iter().enumerate() {
        let ty = y + (h - 72.0) / 2.0 + i as f32 * 24.0;
        u.p.circle(X0 + 22.0, ty + 12.0, 2.0, c.text3);
        u.p.text(tip, X0 + 34.0, ty, W0 - 34.0 - bw - 28.0, 24.0, Size::Small, c.text2, Align::Left);
    }
    if !cfg.keys.is_empty() {
        u.button(X0 + W0 - 12.0 - bw, y + h / 2.0 - 14.0, bw, 28.0, label, None, c.surface2, Action::KeysDefault);
    }
}

fn page_about(u: &mut Ui, d: &UiData) {
    let c = u.p.colors;

    let mut y = Y0;
    u.card(X0, y, W0, 72.0);
    u.badge(X0 + 14.0, y + 12.0, 48.0, true);
    let name = format!("{} {}", app_name(), env!("CARGO_PKG_VERSION"));
    u.p.text(&name, X0 + 74.0, y + 13.0, W0 - 90.0, 24.0, Size::Large, c.text, Align::Left);
    u.p.text(
        t(
            "Tiles your windows by what each app needs · written in Rust",
            "Xếp cửa sổ theo nhu cầu của từng ứng dụng · viết bằng Rust",
        ),
        X0 + 74.0,
        y + 39.0,
        W0 - 90.0,
        18.0,
        Size::Small,
        c.text2,
        Align::Left,
    );

    y += 72.0 + GAP;
    u.card(X0, y, W0, ROW);
    let label = t("Open folder", "Mở thư mục");
    let bw = u.button_width(label, 28.0, false).max(100.0);
    u.icon_tile(X0 + 12.0, y + 10.0, 28.0, (Tone::Amber, "\u{E8B7}", Size::GlyphSmall));
    u.p.text(t("Settings file", "Tệp cài đặt"), X0 + 50.0, y + 5.0, 200.0, 20.0, Size::Item, c.text, Align::Left);
    u.p.text_cut(
        &d.config_path,
        X0 + 50.0,
        y + 25.0,
        W0 - 50.0 - 12.0 - bw - 16.0,
        16.0,
        Size::Small,
        c.text2,
        Align::Left,
    );
    u.button(X0 + W0 - 12.0 - bw, y + 10.0, bw, 28.0, label, None, c.surface2, Action::OpenFolder);

    y += ROW + GAP;
    u.card(X0, y, W0, NOTES_H);
    u.p.text(t("Good to know", "Lưu ý"), X0 + 16.0, y + 6.0, 200.0, 28.0, Size::Item, c.text, Align::Left);
    let notes = [
        t(
            "Full-screen games and videos are never touched.",
            "Trò chơi, video đang toàn màn hình không bao giờ bị đụng tới.",
        ),
        t(
            "With auto arrange on, minimized and maximized windows keep their cell.",
            "Khi bật tự động, cửa sổ thu nhỏ hay phóng to vẫn giữ ô của nó.",
        ),
        t(
            "Apps run as administrator can be moved only if this app runs the same way.",
            "Ứng dụng chạy quyền quản trị chỉ xếp được khi phần mềm này cũng chạy quyền đó.",
        ),
        t(
            "Undo goes back up to 20 steps, one arrange at a time.",
            "Hoàn tác lùi được tới 20 bước, mỗi lần sắp xếp là một bước.",
        ),
        t(
            "A window left alone stays so until it closes, is hidden to the tray, or this app exits.",
            "Cửa sổ được để yên giữ như vậy tới khi nó đóng, ẩn xuống khay hoặc phần mềm này thoát.",
        ),
        t(
            "To leave every window of an app alone, choose its role in Apps.",
            "Muốn để yên mọi cửa sổ của một ứng dụng thì chọn vai trò ở trang Ứng dụng.",
        ),
        t(
            "An app that stops at a minimum size gets a cell it fits in next time.",
            "Ứng dụng không thu nhỏ hơn được nữa thì lần sau được chia ô vừa với nó.",
        ),
    ];
    for (i, note) in notes.iter().enumerate() {
        let ny = y + 36.0 + i as f32 * 26.0;
        u.p.circle(X0 + 22.0, ny + 12.0, 2.0, c.text3);
        u.p.text(note, X0 + 34.0, ny, W0 - 50.0, 24.0, Size::Small, c.text2, Align::Left);
    }
}

/// Draw the whole window and return the clickable areas. / Vẽ toàn bộ cửa sổ và trả về các vùng bấm được.
pub fn paint(p: &Painter, d: &UiData, st: &ViewState) -> Painted {
    let mut u = Ui {
        p,
        st,
        hits: Vec::new(),
        tabs: Vec::new(),
        limit: None,
    };
    let c = p.colors;
    p.fill(0.0, 0.0, W, H, 0.0, c.bg);
    // A faint wash of the accent on the upper part gives depth. / Ánh màu nhấn rất nhẹ ở nửa trên cho nền có chiều sâu.
    p.fill_gradient(0.0, 0.0, W, H * 0.6, 0.0, (c.accent, 0.05), (c.accent, 0.0), false);
    sidebar(&mut u, d);
    u.glass(PANEL_X, OUTER, PANEL_W, SIDE_H, 16.0);
    let (mut max_scroll, mut bar) = (0.0, None);
    match st.page {
        Page::Overview => page_overview(&mut u, d),
        Page::Layout => page_layout(&mut u, d),
        Page::Screens => page_screens(&mut u, d),
        Page::Apps => (max_scroll, bar) = page_apps(&mut u, d),
        Page::Keys => page_keys(&mut u, d),
        Page::About => page_about(&mut u, d),
    }
    if let Some(text) = &st.toast {
        toast(&u, text);
    }
    Painted {
        hits: u.hits,
        tabs: u.tabs,
        max_scroll,
        bar,
    }
}

/// Short message in a pill at the bottom of the panel. / Lời báo ngắn trong viên thuốc ở đáy tấm nội dung.
fn toast(u: &Ui, text: &str) {
    let c = u.p.colors;
    let text = u.shorten(text, Size::Button, W0 - 60.0);
    let (w, h) = (u.p.text_width(&text, Size::Button) + 36.0, 36.0);
    let (x, y) = (PANEL_X + (PANEL_W - w) / 2.0, OUTER + SIDE_H - h - 12.0);
    u.p.fill_alpha(x - 3.0, y - 1.0, w + 6.0, h + 6.0, h / 2.0 + 3.0, 0, 0.18);
    u.p.fill(x, y, w, h, h / 2.0, c.text);
    u.p.text(&text, x + 12.0, y, w - 24.0, h, Size::Button, c.surface, Align::Center);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{palette, start_gdiplus, Fonts, Surface};
    use crate::keys::Hotkey;

    fn render(d: &UiData, st: &ViewState, scale: f32, dark: bool) -> (Painted, Vec<String>, Vec<u8>) {
        start_gdiplus();
        let surface = Surface::new((W * scale) as i32, (H * scale) as i32).unwrap();
        let fonts = Fonts::new(scale);
        let (painted, cut) = {
            let p = Painter::new(&surface, scale, palette(dark), &fonts);
            let painted = paint(&p, d, st);
            (painted, p.cut_texts())
        };
        (painted, cut, surface.to_bmp())
    }

    #[test]
    fn every_page_fits_and_no_two_areas_overlap() {
        let _lock = crate::lang::test_lock();
        let d = UiData::sample();
        // The tips change with these options. / Các mẹo đổi theo những lựa chọn này.
        let mut manual = d.clone();
        manual.cfg.auto = false;
        let mut plain = manual.clone();
        plain.cfg.keep_position = false;
        plain.back = Some(("antigravity ide.exe".into(), "một tiêu đề rất dài ".repeat(12)));
        let mut all_cut: Vec<String> = Vec::new();
        // Changed and switched-off shortcuts, a size typed by hand. / Phím đã đổi, phím đã tắt, cỡ ghi tay.
        plain.cfg.keys.insert("back".into(), Hotkey::parse("Ctrl+Win+Alt+Shift+PgDn"));
        plain.cfg.keys.insert("auto".into(), Hotkey::parse("Ctrl+Win+Alt+Shift+Insert"));
        plain.cfg.keys.insert("hold".into(), None);
        plain.cfg.rescue_pct = 90;
        plain.cfg.set_style(Style::Fixed);
        manual.cfg.set_style(Style::Even);
        plain.taken = Command::ALL.map(|c| c.0).to_vec();
        for (i, why) in [Why::Middle, Why::FixedSize, Why::Zoomed].into_iter().enumerate() {
            let s = Skipped { h: 201 + i as isize, app: "?".into(), title: "một tiêu đề rất dài ".repeat(9), why };
            plain.skipped.push(s);
        }
        plain.this = Some(("một tiêu đề rất dài ".repeat(12), true));
        let views = |page| match page {
            Page::Apps | Page::Keys => vec![false, true],
            _ => vec![false],
        };
        for (d, vi) in [(&d, true), (&d, false), (&manual, true), (&manual, false), (&plain, true), (&plain, false)] {
            crate::lang::force(vi);
            for scale in [1.0, 1.5, 2.5] {
                for (page, second) in Page::ALL.into_iter().flat_map(|p| views(p).into_iter().map(move |v| (p, v))) {
                    let st = ViewState {
                        skipped: second,
                        capture: second.then_some(Command::Undo),
                        toast: Some("Đã lưu. Bấm Sắp xếp để áp dụng cho cửa sổ.".into()),
                        ..ViewState::new(page)
                    };
                    let (painted, cut, bmp) = render(d, &st, scale, false);
                    // One control per action, so focus and clicks can be told apart by it.
                    // Mỗi việc chỉ có một điều khiển, nên phân biệt tiêu điểm và cú bấm theo việc được.
                    for (i, a) in painted.tabs.iter().enumerate() {
                        assert!(!painted.tabs[i + 1..].contains(a), "{page:?}: {a:?}");
                    }
                    assert_eq!(&bmp[..2], b"BM");
                    if !cut.is_empty() {
                        all_cut.push(format!("{page:?} vi={vi} scale={scale}: {cut:?}"));
                    }
                    let in_side = |h: &Hit| h.x + h.w <= ((OUTER + SIDE_W) * scale) as i32 + 1;
                    for p in Page::ALL {
                        assert!(painted.hits.iter().any(|h| h.action == Action::Page(p) && in_side(h)));
                    }
                    assert!(painted.hits.iter().any(|h| h.action == Action::ToggleAuto && in_side(h)));
                    for h in &painted.hits {
                        assert!(h.w > 0 && h.h > 0, "{h:?}");
                        assert!(in_side(h) || h.x >= (PANEL_X * scale) as i32, "{h:?}");
                        assert!(
                            h.x >= 0
                                && h.y >= 0
                                && h.x + h.w <= (W * scale) as i32 + 1
                                && h.y + h.h <= (H * scale) as i32 + 1,
                            "{h:?}"
                        );
                    }
                    for (i, a) in painted.hits.iter().enumerate() {
                        for b in &painted.hits[i + 1..] {
                            let overlap = a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
                            assert!(!overlap, "{page:?} scale {scale}: {a:?} / {b:?}");
                        }
                    }
                }
            }
        }
        assert!(all_cut.is_empty(), "text cut:\n{}", all_cut.join("\n"));
    }

    #[test]
    fn each_page_has_its_controls() {
        let _lock = crate::lang::test_lock();
        crate::lang::force(true);
        let d = UiData::sample();
        let has = |page: Page, action: Action| {
            render(&d, &ViewState::new(page), 1.0, true)
                .0
                .hits
                .iter()
                .any(|h| h.action == action)
        };
        for a in [
            Action::ArrangeHere,
            Action::ArrangeAll,
            Action::NextLayout,
            Action::Equalize,
            Action::Undo,
            Action::ShowSkipped(true),
            Action::Gap(16),
            Action::Language(Lang::En),
            Action::Autostart,
        ] {
            assert!(has(Page::Overview, a.clone()), "{a:?}");
        }
        for a in [
            Action::Style(Style::ByApp),
            Action::Style(Style::Fixed),
            Action::KeepPosition,
            Action::SkipSmall,
            Action::MaxTiles(0),
            Action::MaxTiles(99),
            Action::Forget,
        ] {
            assert!(has(Page::Layout, a.clone()), "{a:?}");
        }
        for a in [
            Action::Spread,
            Action::BringBack,
            Action::RescuePct(75),
            Action::RescuePct(44),
            Action::RescueNew,
        ] {
            assert!(has(Page::Screens, a.clone()), "{a:?}");
        }
        assert!(has(Page::Apps, Action::RoleMenu("chrome.exe".into())));
        // The × is there only for a role the user chose. / Dấu × chỉ có khi người dùng đã chọn vai trò.
        assert!(!has(Page::Apps, Action::ClearRole("chrome.exe".into())));
        assert!(has(Page::Apps, Action::ClearRole("windowsterminal.exe".into())));
        for (cmd, _, _) in Command::ALL {
            assert!(has(Page::Keys, Action::Key(cmd)), "{cmd:?}");
            assert!(!has(Page::Keys, Action::KeyDefault(cmd)), "{cmd:?}");
        }
        assert!(!has(Page::Keys, Action::KeysDefault));
        let st = ViewState { skipped: true, ..ViewState::new(Page::Apps) };
        let hits = render(&d, &st, 1.0, true).0.hits;
        let has = |a: Action| hits.iter().any(|h| h.action == a);
        assert!(has(Action::Hold));
        assert!(has(Action::Release(101)));
        assert!(has(Action::RoleOf(102, "obs64.exe".into())));
        assert!(has(Action::RoleOf(103, "calculatorapp.exe".into())));
        // Nothing can be done here about a pinned window. / Cửa sổ ghim thì ở đây không làm gì được.
        assert!(!hits.iter().any(|h| matches!(h.action, Action::Release(104) | Action::RoleOf(104, _))));
        let has = |page: Page, action: Action| {
            render(&d, &ViewState::new(page), 1.0, true)
                .0
                .hits
                .iter()
                .any(|h| h.action == action)
        };
        assert!(has(Page::About, Action::OpenFolder));
        assert!(has(Page::About, Action::ToggleAuto));
        assert!(!has(Page::About, Action::Autostart));
    }

    #[test]
    fn the_app_list_scrolls() {
        let _lock = crate::lang::test_lock();
        crate::lang::force(true);
        let mut d = UiData::sample();
        for i in 0..8 {
            d.open.push(format!("tool{i}.exe"));
        }
        let list = d.apps();
        // Open apps first, then those with a role; no repeats. / Đang mở trước, rồi tới ứng dụng có vai trò; không trùng.
        assert_eq!(list[0], "acad.exe");
        // Switching windows does not move the rows. / Chuyển cửa sổ không làm các dòng đổi chỗ.
        let mut other = d.clone();
        other.open.reverse();
        assert_eq!(other.apps(), list);
        assert!(list.contains(&"obs64.exe".to_string()));
        assert_eq!(list.len(), 7 + 8 + 1);
        let (top, _, _) = render(&d, &ViewState::new(Page::Apps), 1.0, false);
        assert!(top.max_scroll > 0.0);
        let last = Action::RoleMenu(list.last().unwrap().clone());
        assert!(!top.hits.iter().any(|h| h.action == last));
        // Tab still reaches it, and scrolling to it shows it. / Tab vẫn tới được, và cuộn tới thì thấy nó.
        assert!(top.tabs.contains(&last));
        let st = ViewState {
            scroll: scroll_to(&d, &last, 0.0).clamp(0.0, top.max_scroll),
            ..ViewState::new(Page::Apps)
        };
        assert!(render(&d, &st, 1.0, false).0.hits.iter().any(|h| h.action == last && h.h >= 27));
        // Dragging the thumb to either end. / Kéo con trượt tới hai đầu.
        let bar = top.bar.unwrap();
        assert_eq!(bar.scroll_at(bar.top - 50.0, top.max_scroll), 0.0);
        assert_eq!(bar.scroll_at(bar.top + bar.track, top.max_scroll), top.max_scroll);
        let st = ViewState {
            scroll: top.max_scroll,
            ..ViewState::new(Page::Apps)
        };
        let (end, _, _) = render(&d, &st, 1.0, false);
        assert!(end.hits.iter().any(|h| h.action == last));
        assert!(!end.hits.iter().any(|h| h.action == Action::RoleMenu(list[0].clone())));
    }

    #[test]
    fn preview_merges_stacked_windows() {
        let d = UiData::sample();
        let p = d.preview.expect("sample has a plan");
        assert_eq!(p.windows, 4);
        assert_eq!(p.sides, 1);
        assert_eq!(p.cells.len(), 4);
        assert!(p.cells.iter().any(|c| c.active && c.label == "Google Chrome"));
        // Every cell stays inside the work area. / Mọi ô nằm trong vùng làm việc.
        for c in &p.cells {
            assert!(c.rect.x >= p.area.x && c.rect.right() <= p.area.right());
            assert!(c.rect.y >= p.area.y && c.rect.bottom() <= p.area.bottom());
        }
    }

    #[test]
    fn plain_words_for_shapes_and_roles() {
        let _lock = crate::lang::test_lock();
        crate::lang::force(true);
        assert_eq!(shape_name("m2c", 0), "2 cột");
        assert_eq!(shape_name("m3h", 1), "ô chính + cột + cột phụ");
        assert_eq!(shape_name("m5r2", 0), "lưới 2 hàng");
        assert_eq!(shape_name("m1", 0), "một ô lớn");
        let mut cfg = Config::default();
        assert_eq!(role_label(&cfg, "zalo.exe"), "Tự động: Cột phụ");
        cfg.roles.insert("zalo.exe".into(), Role::Main);
        assert_eq!(role_label(&cfg, "zalo.exe"), "Chính");
        crate::lang::force(false);
        assert_eq!(shape_name("m4v", 0), "4 rows");
        assert_eq!(shape_name("m5r2", 0), "grid, 2 rows");
    }
}
