//! Layout engine of Window Arranger: pure Rust, no Windows calls, so every rule is unit-tested.
//! Bộ máy bố cục của Sắp xếp cửa sổ: Rust thuần, không gọi Windows, nên mọi luật đều kiểm thử được.
//!
//! The app hands over the windows of one monitor (`Tile`) and the usable area; `plan` answers with
//! a tree of cells. All sizes are real pixels of that monitor.
//! Ứng dụng đưa vào các cửa sổ của một màn hình (`Tile`) và vùng dùng được; `plan` trả về một cây
//! các ô. Mọi kích thước là pixel thật của màn hình đó.

pub mod profiles;
pub mod rescue;
mod smart;
mod tree;

pub use profiles::Kind;
pub use smart::{plan, Options, Plan};
pub use tree::{Node, Weights};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }

    pub fn center(&self) -> (f64, f64) {
        (
            self.x as f64 + self.w as f64 / 2.0,
            self.y as f64 + self.h as f64 / 2.0,
        )
    }

    /// All four edges within `tol` pixels of the other rectangle.
    /// Cả bốn cạnh lệch không quá `tol` pixel so với khung kia.
    pub fn near(&self, o: &Rect, tol: i32) -> bool {
        (self.x - o.x).abs() <= tol
            && (self.y - o.y).abs() <= tol
            && (self.right() - o.right()).abs() <= tol
            && (self.bottom() - o.bottom()).abs() <= tol
    }
}

/// Role of an app in the layout. / Vai trò của một ứng dụng trong bố cục.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Role {
    /// Prefers the large cell. / Ưu tiên ô lớn.
    Main,
    Normal,
    /// Narrow column at the side (chat, music). / Cột hẹp bên cạnh (trò chuyện, nhạc).
    Side,
    /// Left alone, never tiled. / Để tự do, không xếp.
    Float,
}

impl Role {
    pub const ALL: [Role; 4] = [Role::Main, Role::Normal, Role::Side, Role::Float];

    pub fn code(self) -> &'static str {
        match self {
            Role::Main => "main",
            Role::Normal => "normal",
            Role::Side => "side",
            Role::Float => "float",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        Role::ALL
            .into_iter()
            .find(|r| r.code().eq_ignore_ascii_case(s.trim()))
    }
}

/// One window to tile. / Một cửa sổ cần xếp.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    /// Window handle value. / Giá trị tay cầm cửa sổ.
    pub id: isize,
    /// Lower-case executable name, e.g. `chrome.exe`. / Tên tệp chạy viết thường.
    pub app: String,
    pub role: Role,
    pub kind: Kind,
    /// Smallest size the window accepts, 0 = unknown. / Cỡ nhỏ nhất cửa sổ chịu, 0 = chưa biết.
    pub min_w: i32,
    pub min_h: i32,
    /// Where the window is now; `None` for a window that just opened (its position means nothing).
    /// Cửa sổ đang ở đâu; `None` với cửa sổ vừa mở (vị trí của nó chưa có ý nghĩa).
    pub now: Option<Rect>,
}

impl Tile {
    pub fn new(id: isize, app: &str, role: Role) -> Tile {
        Tile {
            id,
            app: app.to_string(),
            role,
            kind: profiles::kind(app),
            min_w: 0,
            min_h: 0,
            now: None,
        }
    }
}
