//! The arranger: remembers which window sits in which cell on each monitor of each virtual desktop,
//! asks the layout engine for a plan and moves the windows. Also brings back windows that are too
//! big, too small or lost outside the screens.
//! Bộ xếp: nhớ cửa sổ nào đang ở ô nào trên từng màn hình của từng desktop ảo, hỏi bộ máy bố cục
//! lấy phương án rồi di chuyển các cửa sổ. Kiêm đưa về các cửa sổ quá to, quá nhỏ hoặc lạc ra
//! ngoài màn hình.

use std::collections::{HashMap, HashSet};
use std::mem::{size_of, zeroed};

use layout::{rescue, Plan, Rect, Role, Tile};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetForegroundWindow, GetWindowPlacement, IsWindow, SetWindowPlacement, GA_ROOT,
    GA_ROOTOWNER, WINDOWPLACEMENT,
};

use crate::config::Config;
use crate::win::{self, WinInfo};

/// The latest plan of one monitor. / Phương án gần nhất của một màn hình.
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
    /// Looked at once already. / Đã xem lại một lần.
    pub again: bool,
}

/// Layout memory of one virtual desktop. / Trí nhớ bố cục của một desktop ảo.
#[derive(Default)]
struct Desk {
    /// Cell order per monitor. / Thứ tự ô theo từng màn hình.
    order: HashMap<isize, Vec<isize>>,
    /// Window set tiled last time, per monitor. / Tập cửa sổ đã xếp lần trước, theo màn hình.
    sigs: HashMap<isize, String>,
    plans: HashMap<isize, MonPlan>,
}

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
    undo: Vec<(isize, WINDOWPLACEMENT)>,
    undo_set: HashSet<isize>,
    new_batch: bool,
    /// Windows moved and not yet checked. / Cửa sổ đã di chuyển, chưa kiểm lại.
    placed: Vec<isize>,
    verify_pass: u8,
    /// Windows brought back to the middle: left alone until arranged on purpose.
    /// Cửa sổ đã được đưa về giữa: để yên cho tới khi người dùng chủ động xếp.
    floating: HashSet<isize>,
}

fn is_window(h: isize) -> bool {
    unsafe { IsWindow(h as HWND) != 0 }
}

fn sig(hs: impl Iterator<Item = isize>) -> String {
    let mut v: Vec<isize> = hs.collect();
    v.sort_unstable();
    v.iter().map(|h| h.to_string()).collect::<Vec<_>>().join(",")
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

    /// Windows of the current desktop, without the ones brought back to the middle.
    /// Cửa sổ của desktop hiện tại, bỏ các cửa sổ đã được đưa về giữa.
    fn collect(&mut self, cfg: &Config, auto: bool) -> Vec<WinInfo> {
        let mut wins = win::collect(cfg, auto);
        self.floating.retain(|h| is_window(*h));
        wins.retain(|w| !self.floating.contains(&w.h));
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
                    Some(m) if cfg.respect_min => *m,
                    _ => (0, 0),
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

    fn start_batch(&mut self) {
        self.new_batch = true;
        self.verify_pass = 0;
    }

    fn record_undo(&mut self, h: isize) {
        if self.new_batch {
            self.undo.clear();
            self.undo_set.clear();
            self.new_batch = false;
        }
        if !self.undo_set.insert(h) {
            return;
        }
        let mut wp: WINDOWPLACEMENT = unsafe { zeroed() };
        wp.length = size_of::<WINDOWPLACEMENT>() as u32;
        if unsafe { GetWindowPlacement(h as HWND, &mut wp) } != 0 {
            self.undo.push((h, wp));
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
    /// `promote` = when everything is already in place, pressing again moves the active window to
    /// the lead cell.
    /// Sắp xếp màn hình đang dùng (hoặc tất cả). `dry` = chỉ trả phương án, không di chuyển gì.
    /// `promote` = khi mọi thứ đã đúng chỗ, bấm lần nữa sẽ đưa cửa sổ đang dùng vào ô đầu.
    pub fn arrange(&mut self, cfg: &mut Config, all: bool, dry: bool, promote: bool) -> Vec<(WinInfo, Rect)> {
        // Arranging on purpose takes the active window back into the layout.
        // Chủ động sắp xếp thì cửa sổ đang dùng được đưa trở lại bố cục.
        if !dry {
            self.floating.remove(&foreground_root());
        }
        let wins = self.collect(cfg, false);
        let active = self.active(&wins);
        let target = active
            .and_then(|a| wins.iter().find(|w| w.h == a))
            .map(|w| w.mon)
            .unwrap_or_else(win::monitor_at_cursor);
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
            self.start_batch();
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
            let mut touched = !same;
            if same {
                for w in &group {
                    let Some(t) = self.targets.get(&w.h).copied() else {
                        touched = true;
                        continue;
                    };
                    if w.frame.near(&t, 24) {
                        continue;
                    }
                    touched = true;
                    if win::zoomed(w.h as HWND) {
                        continue;
                    }
                    // The user dragged an edge or a corner since the last arrange: at least two
                    // edges are still where we put them. Move that divider and remember it.
                    // Người dùng đã kéo một cạnh hoặc một góc từ lần xếp trước: ít nhất hai cạnh
                    // vẫn ở chỗ đã đặt. Dịch đường chia đó và nhớ lại.
                    let moved = [
                        w.frame.x - t.x,
                        w.frame.y - t.y,
                        w.frame.right() - t.right(),
                        w.frame.bottom() - t.bottom(),
                    ];
                    let kept = moved.iter().filter(|d| d.abs() <= 3).count();
                    let resized = (w.frame.w - t.w).abs() > 12 || (w.frame.h - t.h).abs() > 12;
                    if kept >= 2 && resized {
                        self.learn(cfg, mon, w);
                    }
                }
            }
            let mut fit = true;
            if promote && !touched {
                if let Some(i) = active.and_then(|a| group.iter().position(|w| w.h == a)) {
                    let role = group[i].role;
                    let first = group.iter().position(|w| w.role == role).unwrap_or(i);
                    if first != i {
                        let w = group.remove(i);
                        group.insert(first, w);
                        fit = false;
                    }
                }
            }
            let hs: Vec<isize> = group.iter().map(|w| w.h).collect();
            let desk = self.desk();
            for list in desk.order.values_mut() {
                list.retain(|h| !hs.contains(h));
            }
            let mut list = hs;
            list.extend(desk.order.remove(&mon).unwrap_or_default());
            desk.order.insert(mon, list);
            self.layout_monitor(cfg, mon, group.clone(), fit);
            for w in group {
                if let Some(t) = self.targets.get(&w.h) {
                    out.push((w, *t));
                }
            }
        }
        out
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

    pub fn undo(&mut self) -> usize {
        let mut n = 0;
        for (h, wp) in self.undo.drain(..) {
            if is_window(h) && unsafe { SetWindowPlacement(h as HWND, &wp) } != 0 {
                n += 1;
            }
            // An undone "bring back" puts the window back into the layout's hands.
            // Hoàn tác "đưa về giữa" thì cửa sổ trở lại cho bố cục quản.
            self.floating.remove(&h);
        }
        self.undo_set.clear();
        n
    }

    /// Back to the default ratios and shape on the current monitor (the side column keeps its width).
    /// Về tỉ lệ và kiểu chia mặc định trên màn hình đang dùng (cột ứng dụng phụ giữ độ rộng).
    pub fn equalize(&mut self, cfg: &mut Config) {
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
            self.arrange(cfg, false, false, false);
        }
    }

    /// Switch the current monitor to the next-best shape and remember the choice.
    /// Chuyển màn hình đang dùng sang kiểu chia tốt kế tiếp và nhớ lựa chọn đó.
    pub fn next_shape(&mut self, cfg: &mut Config) -> bool {
        let mon = self.current_monitor();
        if !self.desk_ref().is_some_and(|d| d.plans.contains_key(&mon)) {
            self.arrange(cfg, false, false, false);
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
            self.arrange(cfg, false, false, false);
        }
        true
    }

    // ---------- bringing windows back / đưa cửa sổ về ----------

    /// Make a window a normal window again, of a comfortable size, in the middle of its screen (or
    /// of the screen under the mouse when it is lost). It is then left alone by auto mode.
    /// Đưa cửa sổ về dạng cửa sổ thường, cỡ vừa phải, ở giữa màn hình của nó (hoặc màn hình dưới chuột
    /// khi nó đã lạc). Sau đó chế độ tự động để yên nó.
    pub fn bring_back(&mut self, cfg: &mut Config, h: isize) -> Option<Rescued> {
        let hw = h as HWND;
        if !is_window(h) || !win::rescuable(hw) {
            return None;
        }
        let mons = win::monitors();
        let works: Vec<Rect> = mons.iter().map(|m| win::work_area(*m)).collect();
        let before = win::frame_of(hw);
        let frame = if win::iconic(hw) { Rect::default() } else { before };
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
        let target = rescue::centered(&frame, &work, cfg.rescue_share(), min, resizable);
        self.start_batch();
        self.record_undo(h);
        win::bring_back(hw, target, resizable);
        self.floating.insert(h);
        self.targets.remove(&h);
        for desk in self.desks.values_mut() {
            for list in desk.order.values_mut() {
                list.retain(|x| *x != h);
            }
        }
        // The other windows close the gap it left. / Các cửa sổ khác lấp chỗ trống nó để lại.
        if cfg.auto {
            self.auto_pass(cfg, true, false, 0);
        }
        Some(Rescued {
            h,
            before,
            target,
            work,
            resizable,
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
            return false;
        }
        let t = rescue::centered(&f, &job.work, 1.0, (0, 0), false);
        if !f.near(&t, 3) {
            win::bring_back(hw, t, false);
        }
        true
    }

    /// A window that just appeared: bring it back if it opened bigger than its screen or outside
    /// every screen. Windows the layout takes care of, maximized ones and full-screen ones are skipped.
    /// Cửa sổ vừa hiện: đưa về nếu nó mở to hơn màn hình hoặc nằm ngoài mọi màn hình. Bỏ qua cửa sổ
    /// đã được bố cục lo, cửa sổ phóng to và cửa sổ toàn màn hình.
    pub fn check_new(&mut self, cfg: &mut Config, h: isize) -> Option<Rescued> {
        let hw = h as HWND;
        if !cfg.rescue_new || !is_window(h) || !win::rescuable(hw) || !win::has_caption(hw) {
            return None;
        }
        if win::zoomed(hw) || win::iconic(hw) || self.targets.contains_key(&h) || self.floating.contains(&h) {
            return None;
        }
        if cfg.roles.get(&win::app_of(hw)) == Some(&Role::Float) {
            return None;
        }
        self.broken(hw).then(|| self.bring_back(cfg, h)).flatten()
    }

    /// Bigger than its screen or lost outside every screen. / To hơn màn hình hoặc lạc ra ngoài mọi màn hình.
    fn broken(&self, hw: HWND) -> bool {
        let mons = win::monitors();
        let works: Vec<Rect> = mons.iter().map(|m| win::work_area(*m)).collect();
        let f = win::frame_of(hw);
        let mon = win::monitor_of(hw);
        if rescue::lost(&f, &works, title_height(mon)) {
            return true;
        }
        rescue::oversized(&f, &win::work_area(mon), &win::monitor_rect(mon))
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
                if let Some(job) = self.bring_back(cfg, hw as isize) {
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
        self.start_batch();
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
            if !cfg.respect_min || !at_corner || !(wide || tall) {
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
        self.start_batch();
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
