//! The arranger: remembers which window sits in which cell on each monitor of each virtual desktop,
//! asks the layout engine for a plan and moves the windows. Also brings back windows that are too
//! big, too small or lost outside the screens.
//! Bộ xếp: nhớ cửa sổ nào đang ở ô nào trên từng màn hình của từng desktop ảo, hỏi bộ máy bố cục
//! lấy phương án rồi di chuyển các cửa sổ. Kiêm đưa về các cửa sổ quá to, quá nhỏ hoặc lạc ra
//! ngoài màn hình.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::mem::{size_of, zeroed};

use layout::{rescue, Plan, Rect, Role, Tile, Weights};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetForegroundWindow, GetWindowPlacement, IsWindow, SetWindowPlacement, GA_ROOT,
    GA_ROOTOWNER, WINDOWPLACEMENT,
};

use crate::config::Config;
use crate::win::{self, Skipped, Why, WinInfo};

/// The latest plan of one monitor. / Phương án gần nhất của một màn hình.
#[derive(Clone)]
pub struct MonPlan {
    pub plan: Plan,
    pub tiles: Vec<Tile>,
}

/// What arranging now would give on one monitor (nothing moves). / Kết quả nếu sắp xếp ngay trên một màn hình.
pub struct Screen {
    pub work: Rect,
    pub plan: Option<MonPlan>,
    pub current: bool,
    pub primary: bool,
}

/// A window just brought back, to look at again once it has moved.
/// Cửa sổ vừa được đưa về, để xem lại khi nó đã di chuyển xong.
#[derive(Clone, Copy, Debug)]
pub struct Rescued {
    pub h: isize,
    pub before: Rect,
    pub target: Rect,
    pub work: Rect,
    pub resizable: bool,
    /// The user asked for it (not the automatic rescue). / Do người dùng yêu cầu (không phải tự cứu).
    pub by_user: bool,
    /// Looked at once already. / Đã xem lại một lần.
    pub again: bool,
}

/// How a window came to our attention; later = checked more strictly.
/// Vì sao cửa sổ được xem tới; càng về sau càng xét chặt.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Seen {
    /// The user switched to it: only when its title bar cannot be reached.
    /// Người dùng chuyển sang nó: chỉ khi không với tới thanh tiêu đề.
    Focused,
    /// Restored from minimized: when most of it is hidden. / Mở lại từ thu nhỏ: khi phần lớn bị khuất.
    Restored,
    /// Just appeared: also when it is bigger than the screen. / Vừa hiện: cả khi to hơn màn hình.
    New,
}

/// Result of asking for another shape. / Kết quả khi xin kiểu chia khác.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Changed,
    /// This number of windows has only one shape. / Số cửa sổ này chỉ có một kiểu chia.
    Only,
    /// Choosing the layout by app is switched off. / Đang tắt việc chọn kiểu chia theo ứng dụng.
    Fixed,
}

/// Automatic rescues of one window before giving up (some apps insist on their place).
/// Số lần tự cứu một cửa sổ trước khi thôi (có ứng dụng cứ đòi giữ chỗ của nó).
const MAX_TRIES: u8 = 3;

/// Layout memory of one virtual desktop. / Trí nhớ bố cục của một desktop ảo.
#[derive(Clone, Default)]
struct Desk {
    /// Cell order per monitor. / Thứ tự ô theo từng màn hình.
    order: HashMap<isize, Vec<isize>>,
    /// Window set tiled last time, per monitor. / Tập cửa sổ đã xếp lần trước, theo màn hình.
    sigs: HashMap<isize, String>,
    plans: HashMap<isize, MonPlan>,
}

/// The layout memory before a command. Undo puts it back together with the windows, so that the next
/// command starts from the same place as if the undone one had never run.
/// Trí nhớ bố cục trước một lệnh. Hoàn tác trả lại nó cùng với các cửa sổ, để lệnh kế tiếp bắt đầu y như
/// khi lệnh vừa hoàn tác chưa từng chạy.
#[derive(Clone)]
struct Before {
    /// Ratios and shapes; none once the user asked to forget them.
    /// Tỉ lệ và kiểu chia; không còn khi người dùng đã bảo quên.
    learned: Option<(Weights, BTreeMap<String, String>)>,
    desks: HashMap<u128, Desk>,
    targets: HashMap<isize, Rect>,
    floating: HashSet<isize>,
    held: HashSet<isize>,
}

/// One undo step. / Một bước hoàn tác.
struct Step {
    windows: Vec<(isize, WINDOWPLACEMENT)>,
    before: Before,
}

/// Undo goes back this many commands. / Hoàn tác lùi được chừng này lệnh.
const MAX_STEPS: usize = 20;

#[derive(Default)]
pub struct Arranger {
    /// Last app window the user worked in. / Cửa sổ ứng dụng người dùng vừa làm việc.
    pub last_fg: isize,
    /// Last window of another program the user was in, whatever its kind (for "bring back").
    /// Cửa sổ của chương trình khác người dùng vừa ở, loại nào cũng được (cho lệnh "đưa về giữa").
    pub last_any: isize,
    /// Apps used in this session, newest first. / Các ứng dụng đã dùng trong phiên này, mới nhất trước.
    pub recent: Vec<String>,
    desks: HashMap<u128, Desk>,
    /// Virtual desktop on screen, 0 = unknown. / Desktop ảo đang hiện, 0 = không rõ.
    cur: u128,
    targets: HashMap<isize, Rect>,
    zoomed: HashSet<isize>,
    /// Latest step last. / Bước mới nhất ở cuối.
    undo: Vec<Step>,
    /// Memory at the start of a command that has not changed anything yet.
    /// Trí nhớ lúc bắt đầu một lệnh chưa làm thay đổi gì.
    pending: Option<Before>,
    new_batch: bool,
    /// Steps of one command share one undo batch. / Các bước của một lệnh chung một lượt hoàn tác.
    hold_batch: bool,
    /// Windows moved and not yet checked. / Cửa sổ đã di chuyển, chưa kiểm lại.
    placed: Vec<isize>,
    verify_pass: u8,
    /// Windows brought back to the middle: auto mode leaves them alone; the next arrange on purpose
    /// takes them in like any other window.
    /// Cửa sổ đã được đưa về giữa: chế độ tự động để yên; lần chủ động sắp xếp kế tiếp tính chúng như
    /// mọi cửa sổ khác.
    floating: HashSet<isize>,
    /// Windows the user told us to leave alone, until they close. / Cửa sổ người dùng bảo để yên, tới khi nó đóng.
    held: HashSet<isize>,
    /// Automatic rescues so far, per window. / Số lần đã tự cứu, theo cửa sổ.
    tries: HashMap<isize, u8>,
}

fn is_window(h: isize) -> bool {
    unsafe { IsWindow(h as HWND) != 0 }
}

fn sig(hs: impl Iterator<Item = isize>) -> String {
    let mut v: Vec<isize> = hs.collect();
    v.sort_unstable();
    v.iter().map(|h| h.to_string()).collect::<Vec<_>>().join(",")
}

/// The user dragged an edge or a corner of a window placed on `t`: its size changed while at least two
/// edges are still where we put them.
/// Người dùng đã kéo một cạnh hoặc một góc của cửa sổ được đặt ở `t`: cỡ đã đổi mà ít nhất hai cạnh vẫn
/// ở chỗ đã đặt.
fn edge_dragged(f: &Rect, t: &Rect) -> bool {
    let moved = [f.x - t.x, f.y - t.y, f.right() - t.right(), f.bottom() - t.bottom()];
    let kept = moved.iter().filter(|d| d.abs() <= 3).count();
    kept >= 2 && ((f.w - t.w).abs() > 12 || (f.h - t.h).abs() > 12)
}

/// The window is still where `wp` recorded it. / Cửa sổ vẫn ở đúng chỗ mà `wp` đã ghi.
fn same_place(h: isize, wp: &WINDOWPLACEMENT) -> bool {
    let mut now: WINDOWPLACEMENT = unsafe { zeroed() };
    now.length = size_of::<WINDOWPLACEMENT>() as u32;
    let ok = unsafe { GetWindowPlacement(h as HWND, &mut now) };
    let (a, b) = (&wp.rcNormalPosition, &now.rcNormalPosition);
    ok != 0 && now.showCmd == wp.showCmd && (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
}

/// What came of moving a window to the first cell. `Some(role)` = a group with a higher role comes
/// before its own, so the window only leads the group of that role.
/// Kết quả đưa một cửa sổ lên ô đầu. `Some(vai trò)` = còn nhóm vai trò cao hơn đứng trước, nên cửa sổ
/// chỉ đứng đầu nhóm vai trò đó.
pub enum Lead {
    Moved(Option<Role>),
    Already(Option<Role>),
    NotArranged,
}

fn foreground_root() -> isize {
    unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) as isize }
}

impl Arranger {
    fn desk(&mut self) -> &mut Desk {
        self.desks.entry(self.cur).or_default()
    }

    fn desk_ref(&self) -> Option<&Desk> {
        self.desks.get(&self.cur)
    }

    /// Virtual desktop on screen at the last look. / Desktop ảo đang hiện ở lần xem gần nhất.
    pub fn desktop(&self) -> u128 {
        self.cur
    }

    /// Windows of the current desktop. Auto mode does not see the ones brought back to the middle.
    /// Cửa sổ của desktop hiện tại. Chế độ tự động không thấy các cửa sổ đã được đưa về giữa.
    fn collect(&mut self, cfg: &Config, auto: bool) -> Vec<WinInfo> {
        let mut wins = win::collect(cfg, auto);
        self.floating.retain(|h| is_window(*h));
        self.tries.retain(|h, _| is_window(*h));
        self.held.retain(|h| is_window(*h) && win::visible(*h as HWND));
        wins.retain(|w| !self.held.contains(&w.h));
        if auto {
            wins.retain(|w| !self.floating.contains(&w.h));
        }
        self.cur = win::current_desktop(&wins);
        wins
    }

    // ---------- planning / lập phương án ----------

    fn plan_monitor(&self, cfg: &Config, mon: isize, group: &[WinInfo], fit: bool) -> Option<MonPlan> {
        let (scale, g) = (win::scale_of(mon), cfg.gap);
        let wa = win::work_area(mon);
        let area = Rect::new(wa.x + g, wa.y + g, wa.w - 2 * g, wa.h - 2 * g);
        let tiles: Vec<Tile> = group
            .iter()
            .map(|w| {
                let (mw, mh) = match cfg.mins.get(&w.app) {
                    Some(m) => *m,
                    None => (0, 0),
                };
                Tile {
                    id: w.h,
                    app: w.app.clone(),
                    role: w.role,
                    kind: w.kind,
                    min_w: ((mw as f64 * scale).round() as i32).min(area.w),
                    min_h: ((mh as f64 * scale).round() as i32).min(area.h),
                    now: if w.fresh { None } else { Some(w.frame) },
                }
            })
            .collect();
        let plan = layout::plan(&tiles, area, &cfg.options(scale), &cfg.weights, &cfg.shapes, fit)?;
        Some(MonPlan { plan, tiles })
    }

    fn start_batch(&mut self, cfg: &Config) {
        if self.hold_batch {
            return;
        }
        self.pending = Some(Before {
            learned: Some((cfg.weights.clone(), cfg.shapes.clone())),
            desks: self.desks.clone(),
            targets: self.targets.clone(),
            floating: self.floating.clone(),
            held: self.held.clone(),
        });
        self.new_batch = true;
        self.verify_pass = 0;
    }

    fn open_batch(&mut self) {
        if self.new_batch {
            self.new_batch = false;
            if let Some(before) = self.pending.take() {
                self.undo.push(Step {
                    windows: Vec::new(),
                    before,
                });
                if self.undo.len() > MAX_STEPS {
                    self.undo.remove(0);
                }
            }
        }
    }

    fn record_undo(&mut self, h: isize) {
        self.open_batch();
        let Some(step) = self.undo.last_mut() else {
            return;
        };
        if step.windows.iter().any(|w| w.0 == h) {
            return;
        }
        let mut wp: WINDOWPLACEMENT = unsafe { zeroed() };
        wp.length = size_of::<WINDOWPLACEMENT>() as u32;
        if unsafe { GetWindowPlacement(h as HWND, &mut wp) } != 0 {
            step.windows.push((h, wp));
        }
    }

    fn place(&mut self, h: isize, t: Rect) {
        let hw = h as HWND;
        // Already in place: do not touch it, no flicker. / Đã đúng chỗ: không động vào, không nháy hình.
        if !win::zoomed(hw) && win::frame_of(hw).near(&t, 3) {
            return;
        }
        self.record_undo(h);
        win::move_to(hw, t);
        if !self.placed.contains(&h) {
            self.placed.push(h);
        }
    }

    /// Plan one monitor and move its windows. `fit` = windows may change cells to move less.
    /// Lập phương án cho một màn hình rồi di chuyển cửa sổ. `fit` = cửa sổ được đổi ô để đi ít hơn.
    fn layout_monitor(&mut self, cfg: &mut Config, mon: isize, group: Vec<WinInfo>, fit: bool) {
        self.desk().sigs.insert(mon, sig(group.iter().map(|w| w.h)));
        if group.is_empty() {
            self.desk().plans.remove(&mon);
            return;
        }
        let Some(mp) = self.plan_monitor(cfg, mon, &group, fit) else {
            return;
        };
        if fit {
            // Write the cell order chosen by the engine back to the list (parked windows keep their slots).
            // Ghi thứ tự ô bộ máy đã chọn vào danh sách (cửa sổ đang đỗ vẫn giữ chỗ của nó).
            let seq: Vec<isize> = mp.plan.order.iter().map(|&i| mp.tiles[i].id).collect();
            if let Some(list) = self.desk().order.get_mut(&mon) {
                let mut next = seq.iter();
                for slot in list.iter_mut() {
                    if seq.contains(slot) {
                        if let Some(h) = next.next() {
                            *slot = *h;
                        }
                    }
                }
            }
        }
        for (i, r) in mp.plan.cells.clone() {
            let h = mp.tiles[i].id;
            self.targets.insert(h, r);
            self.place(h, r);
        }
        self.desk().plans.insert(mon, mp);
    }

    fn relayout(&mut self, cfg: &mut Config, mon: isize, wins: &[WinInfo], fit: bool) {
        let Some(list) = self.desk().order.get_mut(&mon) else {
            return;
        };
        list.retain(|h| wins.iter().any(|w| w.h == *h));
        let group: Vec<WinInfo> = list
            .iter()
            .filter_map(|h| wins.iter().find(|w| w.h == *h && !w.parked))
            .cloned()
            .collect();
        self.layout_monitor(cfg, mon, group, fit);
    }

    fn active(&self, wins: &[WinInfo]) -> Option<isize> {
        let fg = foreground_root();
        wins.iter()
            .find(|w| w.h == fg && !w.parked)
            .or_else(|| wins.iter().find(|w| w.h == self.last_fg && !w.parked))
            .map(|w| w.h)
    }

    /// Monitor the user is working on. / Màn hình người dùng đang làm việc.
    pub fn current_monitor(&self) -> isize {
        let fg = foreground_root() as HWND;
        if !fg.is_null() && win::eligible(fg) {
            return win::monitor_of(fg);
        }
        if self.last_fg != 0 && is_window(self.last_fg) {
            return win::monitor_of(self.last_fg as HWND);
        }
        win::monitor_at_cursor()
    }

    /// Windows of one monitor in cell order: known windows keep their slots, the others follow
    /// in stacking order (the active one first when nothing is known yet).
    /// Cửa sổ của một màn hình theo thứ tự ô: cửa sổ đã biết giữ chỗ, phần còn lại theo thứ tự
    /// chồng (cửa sổ đang dùng đứng đầu khi chưa biết gì).
    fn group_for(&self, wins: &[WinInfo], mon: isize, active: Option<isize>) -> Vec<WinInfo> {
        let mut group: Vec<WinInfo> = wins.iter().filter(|w| w.mon == mon).cloned().collect();
        let known: Vec<isize> = match self.desk_ref().and_then(|d| d.order.get(&mon)) {
            Some(list) => list
                .iter()
                .copied()
                .filter(|h| group.iter().any(|w| w.h == *h))
                .collect(),
            None => Vec::new(),
        };
        if known.is_empty() {
            if let Some(i) = active.and_then(|a| group.iter().position(|w| w.h == a)) {
                let w = group.remove(i);
                group.insert(0, w);
            }
        } else {
            group.sort_by_key(|w| known.iter().position(|h| *h == w.h).unwrap_or(usize::MAX));
        }
        group
    }

    fn learn(&self, cfg: &mut Config, mon: isize, w: &WinInfo) -> bool {
        let Some(mp) = self.desk_ref().and_then(|d| d.plans.get(&mon)) else {
            return false;
        };
        let Some(i) = mp.tiles.iter().position(|t| t.id == w.h) else {
            return false;
        };
        let hit = mp.plan.root.learn_resize(i, w.frame, &mut cfg.weights);
        cfg.dirty |= hit;
        hit
    }

    fn stacked(&self, cfg: &Config, mon: isize, group: &[WinInfo]) -> usize {
        self.plan_monitor(cfg, mon, group, true)
            .map(|mp| rescue::stacked(&mp.plan))
            .unwrap_or(0)
    }

    /// Windows that would have to share a cell go to the monitor with the fewest windows that
    /// still gives each of them a cell of its own. The active window never changes monitor.
    /// Cửa sổ phải dùng chung ô được chuyển sang màn hình ít cửa sổ nhất mà vẫn cho mỗi cửa sổ một ô
    /// riêng. Cửa sổ đang dùng không bao giờ bị đổi màn hình.
    fn spread(&self, cfg: &Config, groups: &mut [(isize, Vec<WinInfo>)], active: Option<isize>) -> usize {
        let mut moved = 0;
        let mut blocked: HashSet<isize> = HashSet::new();
        for _ in 0..32 {
            let Some(src) = (0..groups.len())
                .find(|&i| !blocked.contains(&groups[i].0) && self.stacked(cfg, groups[i].0, &groups[i].1) > 0)
            else {
                break;
            };
            let pick = groups[src]
                .1
                .iter()
                .rposition(|w| Some(w.h) != active && w.role != Role::Side);
            let Some(pick) = pick else {
                blocked.insert(groups[src].0);
                continue;
            };
            let w = groups[src].1[pick].clone();
            let dst = (0..groups.len())
                .filter(|&i| i != src)
                .filter_map(|i| {
                    let mut g = groups[i].1.clone();
                    let mut c = w.clone();
                    c.mon = groups[i].0;
                    c.fresh = true;
                    g.push(c);
                    (self.stacked(cfg, groups[i].0, &g) == 0).then_some((groups[i].1.len(), i))
                })
                .min();
            let Some((_, d)) = dst else {
                blocked.insert(groups[src].0);
                continue;
            };
            let mut w = groups[src].1.remove(pick);
            w.mon = groups[d].0;
            w.fresh = true;
            groups[d].1.push(w);
            moved += 1;
        }
        moved
    }

    // ---------- arranging on request / sắp xếp theo yêu cầu ----------

    /// Arrange the current monitor (or all). `dry` = only return the plan, move nothing.
    /// `lead` = window that takes the first cell of its role.
    /// Sắp xếp màn hình đang dùng (hoặc tất cả). `dry` = chỉ trả phương án, không di chuyển gì.
    /// `lead` = cửa sổ được nhận ô đầu trong nhóm vai trò của nó.
    pub fn arrange(&mut self, cfg: &mut Config, all: bool, dry: bool, lead: Option<isize>) -> Vec<(WinInfo, Rect)> {
        let wins = self.collect(cfg, false);
        let active = lead.or_else(|| self.active(&wins));
        let target = active
            .and_then(|a| wins.iter().find(|w| w.h == a))
            .map(|w| w.mon)
            .unwrap_or_else(|| self.current_monitor());
        let mons: Vec<isize> = if all {
            let mut list = win::monitors();
            for w in &wins {
                if !list.contains(&w.mon) {
                    list.push(w.mon);
                }
            }
            list
        } else {
            vec![target]
        };
        let mut groups: Vec<(isize, Vec<WinInfo>)> =
            mons.iter().map(|&m| (m, self.group_for(&wins, m, active))).collect();
        if all && cfg.spread && groups.len() > 1 {
            self.spread(cfg, &mut groups, active);
        }
        let mut out = Vec::new();
        if !dry {
            self.start_batch(cfg);
        }
        for (mon, mut group) in groups {
            if dry {
                if let Some(mp) = self.plan_monitor(cfg, mon, &group, true) {
                    for (i, r) in &mp.plan.cells {
                        if let Some(w) = group.iter().find(|w| w.h == mp.tiles[*i].id) {
                            let mut w = w.clone();
                            w.mon = mon;
                            out.push((w, *r));
                        }
                    }
                }
                continue;
            }
            let same = self.desk_ref().is_some_and(|d| {
                d.plans.contains_key(&mon) && d.sigs.get(&mon) == Some(&sig(group.iter().map(|w| w.h)))
            });
            if same {
                for w in &group {
                    let Some(t) = self.targets.get(&w.h).copied() else {
                        continue;
                    };
                    if w.frame.near(&t, 24) || win::zoomed(w.h as HWND) {
                        continue;
                    }
                    // Move the divider the user dragged and remember it. / Dịch đường chia người dùng đã kéo và nhớ lại.
                    if edge_dragged(&w.frame, &t) {
                        self.learn(cfg, mon, w);
                    }
                }
            }
            let mut fit = true;
            if lead.is_some() {
                // The others stay near where they are; only the leading window jumps the queue.
                // Các cửa sổ khác vẫn ở gần chỗ đang đứng; chỉ cửa sổ được đưa lên là vượt hàng.
                if let Some(mp) = self.plan_monitor(cfg, mon, &group, true) {
                    let seq: Vec<isize> = mp.plan.order.iter().map(|&i| mp.tiles[i].id).collect();
                    group.sort_by_key(|w| seq.iter().position(|h| *h == w.h).unwrap_or(usize::MAX));
                }
            }
            if let Some(i) = lead.and_then(|a| group.iter().position(|w| w.h == a)) {
                let role = group[i].role;
                let first = group.iter().position(|w| w.role == role).unwrap_or(i);
                let w = group.remove(i);
                group.insert(first, w);
                fit = false;
            }
            self.adopt(mon, &group);
            self.layout_monitor(cfg, mon, group.clone(), fit);
            for w in group {
                if let Some(t) = self.targets.get(&w.h) {
                    out.push((w, *t));
                }
            }
        }
        out
    }

    /// The windows of `group` get the first cells of a monitor, in this order, and are the layout's
    /// again if they had been brought back to the middle.
    /// Các cửa sổ trong `group` nhận những ô đầu của một màn hình theo thứ tự này, và lại thuộc bố cục
    /// nếu trước đó đã được đưa về giữa.
    fn adopt(&mut self, mon: isize, group: &[WinInfo]) {
        let hs: Vec<isize> = group.iter().map(|w| w.h).collect();
        for h in &hs {
            self.floating.remove(h);
        }
        let desk = self.desk();
        for list in desk.order.values_mut() {
            list.retain(|h| !hs.contains(h));
        }
        let mut list = hs;
        list.extend(desk.order.remove(&mon).unwrap_or_default());
        desk.order.insert(mon, list);
    }

    /// Auto mode is off and a setting changed: lay out again the monitors that were arranged before
    /// and still look that way, i.e. every window is in its cell or only had an edge dragged (that ratio
    /// is learned first). Only the windows of that layout move, plus those of `app` (whose role just
    /// changed). Returns false when there was nothing to update.
    /// Đang tắt tự động mà cài đặt vừa đổi: xếp lại các màn hình đã được xếp và vẫn còn nguyên như thế,
    /// tức mọi cửa sổ còn trong ô hoặc chỉ bị kéo cạnh (tỉ lệ đó được học trước). Chỉ các cửa sổ của bố
    /// cục đó di chuyển, thêm cửa sổ của `app` (vừa đổi vai trò). Trả về false khi không có gì để cập nhật.
    pub fn reapply(&mut self, cfg: &mut Config, app: Option<&str>) -> bool {
        let wins = self.collect(cfg, false);
        let mut jobs: Vec<(isize, Vec<WinInfo>)> = Vec::new();
        for mon in win::monitors() {
            let Some(mp) = self.desk_ref().and_then(|d| d.plans.get(&mon)) else {
                continue;
            };
            let ids: Vec<isize> = mp.tiles.iter().map(|t| t.id).collect();
            let mut group = self.group_for(&wins, mon, None);
            group.retain(|w| !w.parked && (ids.contains(&w.h) || app == Some(w.app.as_str())));
            // A minimized window still has its cell; closed windows and those the settings now leave out
            // do not count.
            // Cửa sổ thu nhỏ vẫn có ô của nó; không tính cửa sổ đã đóng và cửa sổ mà cài đặt nay để ngoài.
            if ids.iter().any(|h| is_window(*h) && win::iconic(*h as HWND)) {
                continue;
            }
            let mut old = wins.iter().filter(|w| ids.contains(&w.h)).peekable();
            let intact = old.peek().is_some()
                && old.all(|w| {
                    !w.parked
                        && w.mon == mon
                        && self
                            .targets
                            .get(&w.h)
                            .is_some_and(|t| w.frame.near(t, 24) || edge_dragged(&w.frame, t))
                });
            if intact {
                jobs.push((mon, group));
            }
        }
        if jobs.is_empty() {
            return false;
        }
        self.start_batch(cfg);
        for (mon, group) in jobs {
            for w in &group {
                let t = self.targets.get(&w.h).copied();
                if t.is_some_and(|t| !w.frame.near(&t, 24) && edge_dragged(&w.frame, &t)) {
                    self.learn(cfg, mon, w);
                }
            }
            self.adopt(mon, &group);
            self.layout_monitor(cfg, mon, group, true);
        }
        true
    }

    /// What arranging now would give on every monitor of the current desktop (nothing moves).
    /// Kết quả nếu sắp xếp ngay trên từng màn hình của desktop hiện tại (không di chuyển gì).
    pub fn screens(&mut self, cfg: &Config) -> Vec<Screen> {
        let wins = self.collect(cfg, false);
        let active = self.active(&wins);
        let here = active
            .and_then(|a| wins.iter().find(|w| w.h == a))
            .map(|w| w.mon)
            .unwrap_or_else(|| self.current_monitor());
        let mut mons = win::monitors();
        if !mons.contains(&here) {
            mons.push(here);
        }
        mons.into_iter()
            .map(|mon| {
                let group = self.group_for(&wins, mon, active);
                Screen {
                    work: win::work_area(mon),
                    plan: self.plan_monitor(cfg, mon, &group, true),
                    current: mon == here,
                    primary: win::is_primary(mon),
                }
            })
            .collect()
    }

    /// Put back what the last command changed; again for the one before it. Returns false when there
    /// was nothing to undo.
    /// Trả lại những gì lệnh gần nhất đã đổi; gọi nữa thì tới lệnh trước đó. Trả về false khi không có gì
    /// để hoàn tác.
    pub fn undo(&mut self, cfg: &mut Config) -> bool {
        // The windows just moved must not be put back in their cells by the check that follows a move.
        // Bước kiểm lại sau khi di chuyển không được đặt các cửa sổ này vào ô lần nữa.
        self.placed.clear();
        self.verify_pass = 2;
        self.new_batch = false;
        let mut done = false;
        // A step whose windows are all closed or never moved changes nothing: go on to the one before.
        // Bước mà mọi cửa sổ đã đóng hoặc không hề di chuyển thì không đổi được gì: lùi tiếp bước trước.
        while !done {
            let Some(Step { windows, before }) = self.undo.pop() else {
                break;
            };
            if let Some((weights, shapes)) = before.learned {
                if (&weights, &shapes) != (&cfg.weights, &cfg.shapes) {
                    cfg.weights = weights;
                    cfg.shapes = shapes;
                    cfg.dirty = true;
                    done = true;
                }
            }
            self.desks = before.desks;
            self.targets = before.targets;
            self.floating = before.floating;
            done |= self.held != before.held;
            self.held = before.held;
            for (h, wp) in windows {
                if is_window(h) {
                    // A window that never moved (it cannot fit its cell) does not make a step of its own.
                    // Cửa sổ không hề nhúc nhích (vì không vừa ô) thì không tính là đã lùi được một bước.
                    done |= !same_place(h, &wp);
                    unsafe {
                        SetWindowPlacement(h as HWND, &wp);
                    }
                }
            }
        }
        if cfg.auto {
            // Take the windows as they are now, so that the next pass does not move them again.
            // Ghi nhận các cửa sổ như hiện giờ, để lượt tự xếp kế tiếp không di chuyển chúng lần nữa.
            self.auto_pass(cfg, false, false, 0);
        }
        done
    }

    /// The user asked to forget what was learned: undo must not bring it back.
    /// Người dùng bảo quên những gì đã học: hoàn tác không được đem nó trở lại.
    pub fn forget(&mut self) {
        for step in &mut self.undo {
            step.before.learned = None;
        }
    }

    /// Run a command that changes ratios or shapes so that one undo takes all of it back.
    /// Chạy một lệnh làm đổi tỉ lệ hay kiểu chia sao cho một lần hoàn tác trả lại tất cả.
    fn learned_step<T>(&mut self, cfg: &mut Config, f: impl FnOnce(&mut Self, &mut Config) -> T) -> T {
        let before = (cfg.weights.clone(), cfg.shapes.clone());
        self.start_batch(cfg);
        self.hold_batch = true;
        let out = f(self, cfg);
        self.hold_batch = false;
        if (&before.0, &before.1) != (&cfg.weights, &cfg.shapes) {
            self.open_batch();
        }
        out
    }

    /// Back to the default ratios and shape on the current monitor (the side column keeps its width).
    /// Về tỉ lệ và kiểu chia mặc định trên màn hình đang dùng (cột ứng dụng phụ giữ độ rộng).
    pub fn equalize(&mut self, cfg: &mut Config) {
        self.learned_step(cfg, |a, cfg| a.equalize_now(cfg));
    }

    fn equalize_now(&mut self, cfg: &mut Config) {
        let mon = self.current_monitor();
        if let Some(mp) = self.desk_ref().and_then(|d| d.plans.get(&mon)) {
            let mut keys = Vec::new();
            mp.plan.root.keys(&mut keys);
            for key in keys {
                if !key.contains(":side|") {
                    cfg.weights.remove(&key);
                }
            }
            cfg.shapes.remove(&mp.plan.sig);
            cfg.dirty = true;
        }
        if cfg.auto {
            self.auto_pass(cfg, true, false, mon);
        } else {
            self.arrange(cfg, false, false, None);
        }
    }

    /// Switch the current monitor to the next-best shape and remember the choice.
    /// Chuyển màn hình đang dùng sang kiểu chia tốt kế tiếp và nhớ lựa chọn đó.
    pub fn next_shape(&mut self, cfg: &mut Config) -> Shape {
        if !cfg.smart_shape {
            return Shape::Fixed;
        }
        if self.learned_step(cfg, |a, cfg| a.next_shape_now(cfg)) {
            Shape::Changed
        } else {
            Shape::Only
        }
    }

    fn next_shape_now(&mut self, cfg: &mut Config) -> bool {
        let mon = self.current_monitor();
        if !self.desk_ref().is_some_and(|d| d.plans.contains_key(&mon)) {
            self.arrange(cfg, false, false, None);
        }
        let Some(mp) = self.desk_ref().and_then(|d| d.plans.get(&mon)) else {
            return false;
        };
        let alts = &mp.plan.alternatives;
        if alts.len() < 2 {
            return false;
        }
        let at = alts.iter().position(|s| *s == mp.plan.shape).unwrap_or(0);
        let (key, next) = (mp.plan.sig.clone(), alts[(at + 1) % alts.len()].clone());
        cfg.shapes.insert(key, next);
        cfg.dirty = true;
        if cfg.auto {
            self.auto_pass(cfg, true, false, mon);
        } else {
            self.arrange(cfg, false, false, None);
        }
        true
    }

    // ---------- one window / một cửa sổ ----------

    /// Window a command about "this window" means: the one in front, or the last one used while the
    /// user is in this app, the tray or the desktop. None when the one in front cannot be arranged.
    /// Cửa sổ mà lệnh về "cửa sổ này" nhắm tới: cửa sổ đang ở trước, hoặc cửa sổ vừa dùng khi người dùng
    /// đang ở phần mềm này, ở khay hay ở màn hình nền. Không có khi cửa sổ đang ở trước không xếp được.
    pub fn this_window(&self) -> Option<isize> {
        let fg = foreground_root();
        if fg != 0 && win::eligible(fg as HWND) {
            return Some(fg);
        }
        let between = fg == 0 || win::own_or_shell(fg as HWND) || win::ONLY_TITLE.get().is_some();
        if between && self.last_fg != 0 && is_window(self.last_fg) {
            return Some(self.last_fg);
        }
        // Test mode: the test windows never take the foreground. / Chế độ thử: cửa sổ thử không bao giờ lên tiền cảnh.
        win::ONLY_TITLE.get()?;
        win::windows().into_iter().find(|h| win::eligible(*h)).map(|h| h as isize)
    }

    /// Give a window the first cell of its role on its monitor. 
    /// Cho một cửa sổ nhận ô đầu trong nhóm vai trò của nó trên màn hình của nó. 
    pub fn promote(&mut self, cfg: &mut Config, h: isize) -> Lead {
        let wins = self.collect(cfg, false);
        let Some(me) = wins.iter().find(|w| w.h == h) else {
            return Lead::NotArranged;
        };
        let group = self.group_for(&wins, me.mon, None);
        let first = group.iter().find(|w| w.role == me.role).map(|w| w.h);
        let behind = group.iter().any(|w| w.role < me.role).then_some(me.role);
        // Already first and in its cell. / Đã đứng đầu và đang ở đúng ô.
        if first == Some(h) && self.targets.get(&h).is_some_and(|t| me.frame.near(t, 24)) {
            return Lead::Already(behind);
        }
        self.arrange(cfg, false, false, Some(h));
        Lead::Moved(behind)
    }

    /// Unknown to auto mode on purpose: held, brought to the middle, or its app is left alone.
    /// Chế độ tự động cố ý không biết tới: đang để yên, vừa đưa về giữa, hoặc ứng dụng của nó được để yên.
    pub fn ignored(&self, cfg: &Config, h: isize) -> bool {
        self.held.contains(&h)
            || self.floating.contains(&h)
            || cfg.role_of(&win::app_of(h as HWND), win::has_max_box(h as HWND)) == Role::Float
    }

    /// A window was hidden, as apps that close to the tray do: for the user it has closed.
    /// Một cửa sổ vừa bị ẩn, như các ứng dụng đóng xuống khay: với người dùng thì nó đã đóng.
    pub fn note_hidden(&mut self, h: isize) {
        if self.held.contains(&h) && !win::visible(h as HWND) {
            self.held.remove(&h);
        }
    }

    pub fn is_held(&self, h: isize) -> bool {
        self.held.contains(&h)
    }

    /// Leave a window alone until it closes, or let it be arranged again. One undo step.
    /// Để yên một cửa sổ tới khi nó đóng, hoặc cho xếp lại. Tính là một bước hoàn tác.
    pub fn hold(&mut self, cfg: &mut Config, h: isize, on: bool) {
        self.start_batch(cfg);
        self.open_batch();
        self.hold_batch = true;
        self.floating.remove(&h);
        if on {
            self.held.insert(h);
            self.targets.remove(&h);
            self.placed.retain(|x| *x != h);
            for desk in self.desks.values_mut() {
                for list in desk.order.values_mut() {
                    list.retain(|x| *x != h);
                }
                // Its cell belongs to nobody now. / Ô của nó giờ không thuộc về cửa sổ nào.
                for t in desk.plans.values_mut().flat_map(|p| p.tiles.iter_mut()) {
                    if t.id == h {
                        t.id = 0;
                    }
                }
            }
        } else {
            self.held.remove(&h);
        }
        if cfg.auto {
            self.auto_pass(cfg, true, false, 0);
        }
        self.hold_batch = false;
    }

    /// Windows on screen that are not arranged, and why. / Các cửa sổ đang hiện mà không được xếp, và lý do.
    pub fn skipped(&self, cfg: &Config) -> Vec<Skipped> {
        let mut list = win::skipped(cfg, |h| {
            if self.held.contains(&h) {
                Some(Why::Held)
            } else if cfg.auto && self.floating.contains(&h) {
                Some(Why::Middle)
            } else {
                None
            }
        });
        list.truncate(60);
        list
    }

    // ---------- bringing windows back / đưa cửa sổ về ----------

    /// Make a window a normal window again in the middle of its screen (the nearest one when it is
    /// lost). A handy size is kept, one too big or too small is changed. Auto mode then leaves it alone
    /// until the next arrange on purpose. `by_user`: also raise it and make it one undo step; the
    /// automatic rescue leaves the user's undo as it is.
    /// Đưa cửa sổ về dạng cửa sổ thường ở giữa màn hình của nó (màn hình gần nhất nếu đã lạc). Cỡ đang
    /// vừa thì giữ, quá to hoặc quá nhỏ mới đổi. Sau đó chế độ tự động để yên nó cho tới lần chủ động sắp
    /// xếp kế tiếp. `by_user`: đưa cả lên trên và tính là một bước hoàn tác; việc tự cứu thì không đụng
    /// tới bước hoàn tác của người dùng.
    pub fn bring_back(&mut self, cfg: &mut Config, h: isize, by_user: bool) -> Option<Rescued> {
        let hw = h as HWND;
        if !is_window(h) || !win::rescuable(hw) {
            return None;
        }
        let mons = win::monitors();
        let works: Vec<Rect> = mons.iter().map(|m| win::work_area(*m)).collect();
        let before = win::frame_of(hw);
        let frame = if win::iconic(hw) { win::normal_size(hw) } else { before };
        // Its own screen, else the nearest one (e.g. after a monitor was unplugged).
        // Màn hình của nó, không thì màn hình gần nhất (vd sau khi rút một màn hình).
        let mon = if win::iconic(hw) || win::zoomed(hw) {
            win::monitor_of(hw)
        } else {
            rescue::screen_of(&frame, &works)
                .map(|i| mons[i])
                .unwrap_or_else(|| win::monitor_of(hw))
        };
        let work = win::work_area(mon);
        let scale = win::scale_of(mon);
        let app = win::app_of(hw);
        let learned = cfg.mins.get(&app).copied().unwrap_or((0, 0));
        let min = (
            ((learned.0.max(rescue::FLOOR.0)) as f64 * scale).round() as i32,
            ((learned.1.max(rescue::FLOOR.1)) as f64 * scale).round() as i32,
        );
        let resizable = win::resizable(hw);
        let small = (
            ((learned.0.max(rescue::SMALL.0)) as f64 * scale).round() as i32,
            ((learned.1.max(rescue::SMALL.1)) as f64 * scale).round() as i32,
        );
        let share = cfg.rescue_share();
        let target = if resizable {
            rescue::back(&frame, &work, share, min, small)
        } else {
            rescue::centered(&frame, &work, share, min, false)
        };
        if by_user {
            self.tries.remove(&h);
            self.start_batch(cfg);
            self.record_undo(h);
        } else {
            *self.tries.entry(h).or_default() += 1;
        }
        win::bring_back(hw, target, resizable);
        if by_user {
            win::raise(hw);
        }
        // With auto mode off, a window rescued by itself is not marked: turning auto mode on later takes it in.
        // Khi tắt tự động, cửa sổ do máy tự cứu không bị đánh dấu: sau này bật tự động thì nó vào bố cục.
        if by_user || cfg.auto {
            self.floating.insert(h);
        }
        self.targets.remove(&h);
        // The other windows close the gap it left. With auto mode off nothing else moves and the
        // window keeps its slot for the next arrange.
        // Các cửa sổ khác lấp chỗ trống nó để lại. Khi tắt tự động thì không gì khác di chuyển và cửa sổ
        // giữ thứ tự ô của nó cho lần sắp xếp sau.
        if cfg.auto {
            for desk in self.desks.values_mut() {
                for list in desk.order.values_mut() {
                    list.retain(|x| *x != h);
                }
            }
            // Same undo step as the command, or as the user's last one for an automatic rescue.
            // Cùng bước hoàn tác với lệnh này; nếu là tự cứu thì cùng bước gần nhất của người dùng.
            let fresh_batch = self.new_batch && !by_user;
            if fresh_batch {
                self.new_batch = false;
            }
            self.verify_pass = 0;
            self.hold_batch = true;
            self.auto_pass(cfg, true, false, 0);
            self.hold_batch = false;
            self.new_batch |= fresh_batch;
        }
        Some(Rescued {
            h,
            before,
            target,
            work,
            resizable,
            by_user,
            again: false,
        })
    }

    /// Look at a window brought back. When the app kept a size of its own, centre it at that size.
    /// Returns false when the window did not move at all (another program blocks it, e.g. one run
    /// as administrator).
    /// Xem lại cửa sổ vừa được đưa về. Nếu ứng dụng giữ cỡ riêng thì đặt giữa theo cỡ đó. Trả về
    /// false khi cửa sổ không nhúc nhích (bị chặn, vd ứng dụng chạy quyền quản trị).
    pub fn check_back(&mut self, job: &mut Rescued) -> bool {
        let hw = job.h as HWND;
        if !is_window(job.h) || win::iconic(hw) {
            return true;
        }
        if win::zoomed(hw) && !job.again {
            win::bring_back(hw, job.target, job.resizable);
            job.again = true;
            return true;
        }
        let f = win::frame_of(hw);
        if f.near(&job.target, 3) {
            return true;
        }
        if f.near(&job.before, 3) && !job.before.near(&job.target, 3) {
            // A busy app may answer late: look once more. / Ứng dụng đang bận có thể đáp chậm: xem thêm một lần.
            let late = !job.again;
            job.again = true;
            return late;
        }
        let t = rescue::centered(&f, &job.work, 1.0, (0, 0), false);
        if !f.near(&t, 3) {
            win::bring_back(hw, t, false);
        }
        true
    }

    /// The window refused to move: stop rescuing it by itself. / Cửa sổ không chịu di chuyển: thôi tự cứu nó.
    pub fn give_up(&mut self, h: isize) {
        self.tries.insert(h, MAX_TRIES);
    }

    /// A window that just appeared, was restored or was switched to: bring it back if it cannot be
    /// seen or reached. Windows auto mode takes care of, maximized ones, full-screen ones and apps set
    /// to "leave alone" are skipped.
    /// Cửa sổ vừa hiện, vừa mở lại từ thu nhỏ hoặc vừa được chuyển sang: đưa về nếu không thấy hoặc
    /// không với tới được. Bỏ qua cửa sổ đã có chế độ tự động lo, cửa sổ phóng to, cửa sổ toàn màn hình
    /// và ứng dụng đặt "để yên".
    pub fn check_seen(&mut self, cfg: &mut Config, h: isize, seen: Seen) -> Option<Rescued> {
        let hw = h as HWND;
        if !cfg.rescue_new || !is_window(h) || !win::rescuable(hw) || !win::has_caption(hw) {
            return None;
        }
        if win::zoomed(hw) || win::iconic(hw) {
            return None;
        }
        if !self.broken(hw, Seen::New) {
            // It stays where it can be seen: start counting afresh. / Nó đã nằm yên ở chỗ nhìn thấy: đếm lại từ đầu.
            self.tries.remove(&h);
            return None;
        }
        if self.tries.get(&h).is_some_and(|n| *n >= MAX_TRIES) {
            return None;
        }
        // Known but never put in a cell (e.g. already there at startup) still needs help.
        // Đã ghi nhận nhưng chưa từng được đặt vào ô (vd có sẵn lúc khởi động) thì vẫn cần cứu.
        if cfg.auto && !self.floating.contains(&h) && self.known(h) && self.targets.contains_key(&h) {
            return None;
        }
        if self.held.contains(&h) || cfg.roles.get(&win::app_of(hw)) == Some(&Role::Float) {
            return None;
        }
        self.broken(hw, seen).then(|| self.bring_back(cfg, h, false)).flatten()
    }

    /// The window needs help, judged by how it came up (see `Seen`).
    /// Cửa sổ cần được cứu, xét theo cách nó hiện ra (xem `Seen`).
    fn broken(&self, hw: HWND, seen: Seen) -> bool {
        let mons = win::monitors();
        let works: Vec<Rect> = mons.iter().map(|m| win::work_area(*m)).collect();
        let f = win::frame_of(hw);
        let mon = win::monitor_of(hw);
        match seen {
            Seen::Focused => rescue::unreachable(&f, &works, title_height(mon)),
            Seen::Restored => rescue::lost(&f, &works, title_height(mon)),
            Seen::New => {
                rescue::lost(&f, &works, title_height(mon))
                    || rescue::oversized(&f, &win::work_area(mon), &win::monitor_rect(mon))
            }
        }
    }

    /// After the monitors changed: bring back every window left outside the screens.
    /// Sau khi đổi màn hình: đưa về mọi cửa sổ bị bỏ lại ngoài màn hình.
    pub fn sweep_lost(&mut self, cfg: &mut Config) -> Vec<Rescued> {
        let mons = win::monitors();
        let works: Vec<Rect> = mons.iter().map(|m| win::work_area(*m)).collect();
        let mut jobs = Vec::new();
        for hw in win::windows() {
            if !win::rescuable(hw) || !win::has_caption(hw) || win::iconic(hw) || win::zoomed(hw) {
                continue;
            }
            let f = win::frame_of(hw);
            if rescue::lost(&f, &works, title_height(win::monitor_of(hw))) {
                if let Some(job) = self.bring_back(cfg, hw as isize, false) {
                    // The monitors changed, not the app's fault. / Do màn hình thay đổi, không phải lỗi của ứng dụng.
                    self.tries.remove(&job.h);
                    jobs.push(job);
                }
            }
        }
        jobs
    }

    // ---------- auto mode / chế độ tự động ----------

    pub fn known(&self, h: isize) -> bool {
        self.desks.values().any(|d| d.order.values().any(|l| l.contains(&h)))
    }

    /// Update the cell order of the current desktop from the windows that exist now. Returns the
    /// monitors whose set changed. Other desktops are not touched.
    /// Cập nhật thứ tự ô của desktop hiện tại theo các cửa sổ hiện có. Trả về các màn hình có tập
    /// cửa sổ thay đổi. Không đụng tới desktop khác.
    fn sync(&mut self, wins: &[WinInfo], added: &mut Vec<isize>) -> HashSet<isize> {
        let present: HashMap<isize, &WinInfo> = wins.iter().map(|w| (w.h, w)).collect();
        let desk = self.desks.entry(self.cur).or_default();
        // Drop closed windows and windows sent to another desktop; a window that moved to another
        // monitor leaves the old one.
        // Bỏ cửa sổ đã đóng và cửa sổ đã sang desktop khác; cửa sổ đã sang màn hình khác thì gỡ khỏi
        // màn hình cũ.
        for (mon, list) in desk.order.iter_mut() {
            list.retain(|h| present.get(h).is_some_and(|w| w.parked || w.mon == *mon));
        }
        // A new window goes to the end of its monitor. / Cửa sổ mới thêm vào cuối màn hình của nó.
        for w in wins {
            if w.parked || desk.order.values().any(|l| l.contains(&w.h)) {
                continue;
            }
            desk.order.entry(w.mon).or_default().push(w.h);
            added.push(w.h);
        }
        let mut changed = HashSet::new();
        for (mon, list) in &desk.order {
            let now = sig(list.iter().copied().filter(|h| !present[h].parked));
            if desk.sigs.get(mon).map(String::as_str).unwrap_or("") != now {
                changed.insert(*mon);
            }
            desk.sigs.insert(*mon, now);
        }
        changed
    }

    /// `place` = false: only record what is there (at startup), move nothing.
    /// `place` = false: chỉ ghi nhận hiện trạng (lúc khởi động), không di chuyển gì.
    pub fn auto_pass(&mut self, cfg: &mut Config, place: bool, force_all: bool, force_mon: isize) -> Vec<isize> {
        let mut wins = self.collect(cfg, true);
        let mut added = Vec::new();
        let mut changed = self.sync(&wins, &mut added);
        if !place || !cfg.auto {
            return Vec::new();
        }
        if force_all {
            changed.extend(self.desk().order.keys().copied());
        }
        if force_mon != 0 {
            changed.insert(force_mon);
        }
        for w in &mut wins {
            w.fresh = added.contains(&w.h);
        }
        // Nothing to place: later touch-ups still belong to the step before.
        // Không có gì để đặt: việc chỉnh lại sau đó vẫn thuộc bước trước.
        if !changed.is_empty() {
            self.start_batch(cfg);
        }
        for mon in changed {
            if force_all || !win::is_fullscreen(mon) {
                self.relayout(cfg, mon, &wins, true);
            }
        }
        added
    }

    /// Newly opened apps often resize themselves after appearing: place them once more.
    /// Ứng dụng mới mở thường tự đặt lại kích thước sau khi hiện: đặt lại một lần nữa.
    pub fn settle(&mut self, hs: &[isize]) {
        // Part of the arrange that placed them, not an undo step of its own.
        // Thuộc về lần xếp đã đặt chúng, không phải một bước hoàn tác riêng.
        self.new_batch = false;
        for &h in hs {
            let hw = h as HWND;
            if let (true, Some(t)) = (is_window(h), self.targets.get(&h).copied()) {
                if !win::iconic(hw) && !win::zoomed(hw) && !win::cloaked(hw) {
                    self.place(h, t);
                }
            }
        }
    }

    pub fn has_placed(&self) -> bool {
        !self.placed.is_empty() && self.verify_pass < 2
    }

    /// Look again at the windows just moved. First look: put back the ones that did not land.
    /// Second look: a window that sits at its corner but stays bigger than its cell cannot
    /// shrink further; remember that size for the app and lay the monitor out again around it.
    /// Xem lại các cửa sổ vừa di chuyển. Lần đầu: đặt lại những cửa sổ chưa vào chỗ. Lần hai: cửa
    /// sổ đã nằm đúng góc mà vẫn to hơn ô thì không thu nhỏ hơn được; nhớ cỡ đó cho ứng dụng rồi
    /// chia lại màn hình quanh nó.
    pub fn verify(&mut self, cfg: &mut Config) {
        let list = std::mem::take(&mut self.placed);
        self.new_batch = false;
        if self.verify_pass >= 2 {
            return;
        }
        let pass = self.verify_pass;
        self.verify_pass += 1;
        let mut again: Vec<isize> = Vec::new();
        for h in list {
            let hw = h as HWND;
            if !is_window(h) || win::iconic(hw) || win::zoomed(hw) || win::cloaked(hw) {
                continue;
            }
            let Some(t) = self.targets.get(&h).copied() else {
                continue;
            };
            let f = win::frame_of(hw);
            if f.near(&t, 3) {
                continue;
            }
            if pass == 0 {
                win::move_to(hw, t);
                self.placed.push(h);
                continue;
            }
            let at_corner = (f.x - t.x).abs() <= 3 && (f.y - t.y).abs() <= 3;
            let (wide, tall) = (f.w > t.w + 6, f.h > t.h + 6);
            if !at_corner || !(wide || tall) {
                continue;
            }
            let mon = win::monitor_of(hw);
            let scale = win::scale_of(mon);
            let logical = |px: i32, on: bool| if on { (px as f64 / scale).ceil() as i32 } else { 0 };
            let (nw, nh) = (logical(f.w, wide), logical(f.h, tall));
            let entry = cfg.mins.entry(win::app_of(hw)).or_insert((0, 0));
            if nw > entry.0 || nh > entry.1 {
                *entry = (entry.0.max(nw), entry.1.max(nh));
                cfg.dirty = true;
                if !again.contains(&mon) {
                    again.push(mon);
                }
            }
        }
        if !again.is_empty() {
            let wins = self.collect(cfg, true);
            for mon in again {
                self.relayout(cfg, mon, &wins, false);
            }
        }
    }

    fn under(&self, h: isize, x: i32, y: i32) -> bool {
        self.targets.get(&h).is_some_and(|t| t.contains(x, y))
    }

    /// The user just moved or resized a window with the mouse.
    /// Người dùng vừa kéo hoặc đổi kích thước một cửa sổ bằng chuột.
    pub fn on_user_moved(&mut self, cfg: &mut Config, h: isize) -> bool {
        if !cfg.auto || !self.targets.contains_key(&h) {
            return false;
        }
        let wins = self.collect(cfg, true);
        let Some(old_mon) = self
            .desk_ref()
            .and_then(|d| d.order.iter().find(|(_, l)| l.contains(&h)).map(|(m, _)| *m))
        else {
            return false;
        };
        let Some(me) = wins.iter().find(|w| w.h == h).cloned() else {
            return false;
        };
        if me.parked {
            return false;
        }
        let (px, py) = win::cursor();
        self.start_batch(cfg);
        if me.mon != old_mon {
            // Dragged to another monitor: insert at the cell under the cursor.
            // Kéo sang màn hình khác: chèn vào ô dưới con trỏ.
            if let Some(list) = self.desk().order.get_mut(&old_mon) {
                list.retain(|x| *x != h);
            }
            let at = self
                .desk_ref()
                .and_then(|d| d.order.get(&me.mon))
                .and_then(|l| l.iter().position(|x| self.under(*x, px, py)));
            let dst = self.desk().order.entry(me.mon).or_default();
            match at {
                Some(i) => dst.insert(i, h),
                None => dst.push(h),
            }
            self.relayout(cfg, old_mon, &wins, false);
            self.relayout(cfg, me.mon, &wins, false);
            return true;
        }
        let t = self.targets[&h];
        if (me.frame.w - t.w).abs() > 12 || (me.frame.h - t.h).abs() > 12 {
            // Edge drag: move the divider, remember the ratio. / Kéo cạnh: dịch đường chia, nhớ tỉ lệ.
            self.learn(cfg, old_mon, &me);
        } else {
            // Dropped on another cell: swap. / Thả vào ô khác: đổi chỗ.
            let swap = self.desk_ref().and_then(|d| d.order.get(&old_mon)).and_then(|l| {
                let j = l.iter().position(|x| *x != h && self.under(*x, px, py))?;
                Some((l.iter().position(|x| *x == h)?, j))
            });
            if let (Some((i, j)), Some(list)) = (swap, self.desk().order.get_mut(&old_mon)) {
                list.swap(i, j);
            }
        }
        self.relayout(cfg, old_mon, &wins, false);
        true
    }

    /// Location events matter only when a window was just maximized or restored, or changed
    /// monitor (e.g. Win+Shift+arrow).
    /// Sự kiện vị trí chỉ đáng quan tâm khi cửa sổ vừa phóng to hoặc khôi phục, hoặc đổi màn hình
    /// (vd Win+Shift+mũi tên).
    pub fn location_matters(&mut self, h: isize) -> bool {
        let hw = h as HWND;
        if unsafe { GetAncestor(hw, GA_ROOT) } != hw {
            return false;
        }
        let z = win::zoomed(hw);
        if z != self.zoomed.contains(&h) {
            if z {
                self.zoomed.insert(h);
            } else {
                self.zoomed.remove(&h);
            }
            return true;
        }
        if let Some(d) = self.desk_ref() {
            for (mon, list) in &d.order {
                if list.contains(&h) {
                    return !z && !win::iconic(hw) && win::monitor_of(hw) != *mon;
                }
            }
        }
        false
    }

    pub fn note_foreground(&mut self, h: HWND) {
        if win::rescuable(h) {
            self.last_any = h as isize;
        }
        let h = unsafe { GetAncestor(h, GA_ROOTOWNER) };
        if h.is_null() || !win::eligible(h) || win::cloaked(h) {
            return;
        }
        self.last_fg = h as isize;
        let app = win::app_of(h);
        if app != "?" {
            self.recent.retain(|a| *a != app);
            self.recent.insert(0, app);
            self.recent.truncate(24);
        }
    }

    /// Window to bring back: the one in front if it can be, else the last one the user was in.
    /// Cửa sổ cần đưa về: cửa sổ đang ở trước nếu được, không thì cửa sổ người dùng vừa ở.
    pub fn back_target(&self) -> Option<isize> {
        let fg = unsafe { GetForegroundWindow() };
        if win::rescuable(fg) {
            return Some(fg as isize);
        }
        if self.last_any != 0 && is_window(self.last_any) && win::rescuable(self.last_any as HWND) {
            return Some(self.last_any);
        }
        // Test mode: the test windows never take the foreground. / Chế độ thử: cửa sổ thử không bao giờ lên tiền cảnh.
        win::ONLY_TITLE.get()?;
        win::windows().into_iter().find(|h| win::rescuable(*h)).map(|h| h as isize)
    }

    /// App of the last used window, if it still exists. / Ứng dụng của cửa sổ vừa dùng, nếu còn.
    pub fn last_app(&self) -> Option<String> {
        (self.last_fg != 0 && is_window(self.last_fg)).then(|| win::app_of(self.last_fg as HWND))
    }
}

/// Height of a title bar on a monitor, in real pixels. / Chiều cao thanh tiêu đề trên một màn hình, theo điểm ảnh thật.
fn title_height(mon: isize) -> i32 {
    (32.0 * win::scale_of(mon)).round() as i32
}
