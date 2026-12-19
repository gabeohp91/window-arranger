//! Choosing a layout: build several candidate shapes, score each against what the apps need, and
//! put every window in the cell nearest to where it already is.
//! Chọn bố cục: dựng vài kiểu chia, chấm điểm từng kiểu theo nhu cầu của các ứng dụng, rồi đặt mỗi
//! cửa sổ vào ô gần chỗ nó đang đứng nhất.

use std::collections::BTreeMap;

use crate::profiles::want;
use crate::tree::{Node, Weights};
use crate::{Rect, Role, Tile};

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Gap between windows, pixels. / Khoảng cách giữa các cửa sổ, pixel.
    pub gap: i32,
    /// Monitor scaling, 1.0 = 96 DPI. / Độ phóng của màn hình, 1.0 = 96 DPI.
    pub scale: f64,
    /// Score several shapes and take the best; off = the fixed shapes of version 1.0.
    /// Chấm điểm nhiều kiểu rồi lấy kiểu tốt nhất; tắt = các kiểu cố định của bản 1.0.
    pub smart_shape: bool,
    /// Default ratios follow the kind of app; off = even splits.
    /// Tỉ lệ mặc định theo loại ứng dụng; tắt = chia đều.
    pub smart_ratio: bool,
    /// Windows go to the cell nearest to their current place.
    /// Cửa sổ vào ô gần chỗ đang đứng nhất.
    pub keep_position: bool,
    /// Never make a cell smaller than a window's known minimum size.
    /// Không để ô nhỏ hơn kích thước tối thiểu đã biết của cửa sổ.
    pub respect_min: bool,
    /// Most cells for the main area; 0 = decide from the room available. Extra windows share the
    /// last cell.
    /// Số ô nhiều nhất cho vùng chính; 0 = tự quyết theo chỗ trống. Cửa sổ dư dùng chung ô cuối.
    pub max_tiles: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            gap: 8,
            scale: 1.0,
            smart_shape: true,
            smart_ratio: true,
            keep_position: true,
            respect_min: true,
            max_tiles: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub root: Node,
    /// Shape of the main area, e.g. `m3h`. / Kiểu chia của vùng chính, vd `m3h`.
    pub shape: String,
    /// Orientation and window counts, e.g. `L:m3s1`; a remembered shape is stored under it.
    /// Hướng màn hình và số cửa sổ, vd `L:m3s1`; kiểu chia đã chọn được nhớ theo khoá này.
    pub sig: String,
    /// Tile indexes in cell order. / Chỉ số cửa sổ theo thứ tự ô.
    pub order: Vec<usize>,
    pub cells: Vec<(usize, Rect)>,
    /// Every shape tried, best first. / Mọi kiểu đã thử, tốt nhất trước.
    pub alternatives: Vec<String>,
    pub score: f64,
}

struct Ctx<'a> {
    tiles: &'a [Tile],
    area: Rect,
    land: bool,
    o: &'static str,
    opt: &'a Options,
    weights: &'a Weights,
}

struct Chosen {
    root: Node,
    shape: String,
    score: f64,
    alternatives: Vec<String>,
}

/// Row count of version 1.0: cells closest to 1.4 wide per 1 high, fewest empty cells.
/// Số hàng theo bản 1.0: ô gần tỉ lệ 1.4 và ít ô trống nhất.
fn best_rows(a: Rect, n: usize, g: i32) -> usize {
    let (mut best_rows, mut best) = (1, f64::MAX);
    for rows in 1..=n {
        let cols = n.div_ceil(rows);
        let cw = (a.w - (cols as i32 - 1) * g) as f64 / cols as f64;
        let ch = (a.h - (rows as i32 - 1) * g) as f64 / rows as f64;
        if cw <= 0.0 || ch <= 0.0 {
            continue;
        }
        let score = (cw / ch / 1.4).ln().abs() + 0.3 * (rows * cols - n) as f64;
        if score < best {
            best = score;
            best_rows = rows;
        }
    }
    best_rows
}

/// Rows of cells; upper rows get fewer windows, so wider cells.
/// Các hàng ô; hàng trên ít cửa sổ hơn nên ô rộng hơn.
fn grid(leaves: &[Vec<usize>], rows: usize, key: &str) -> Node {
    let k = leaves.len();
    let (base, rem) = (k / rows, k % rows);
    let mut at = 0;
    let mut row_nodes = Vec::new();
    for i in 0..rows {
        let count = base + usize::from(i >= rows - rem);
        let kids = leaves[at..at + count]
            .iter()
            .map(|l| Node::leaf(l.clone()))
            .collect();
        row_nodes.push(Node::split(true, format!("{key}.{i}"), kids));
        at += count;
    }
    Node::split(false, key, row_nodes)
}

/// Candidate trees for the main area. `leaves` are the cells in order; the last one may hold a
/// stack. Shape ids: `c` columns, `v` rows, `h` lead cell + stack beside it, `t` lead cell + row
/// under it, `rN` grid of N rows.
/// Các cây ứng viên cho vùng chính. `leaves` là các ô theo thứ tự; ô cuối có thể chứa chồng cửa sổ.
/// Mã kiểu: `c` các cột, `v` các hàng, `h` ô đầu + cột bên cạnh, `t` ô đầu + hàng bên dưới,
/// `rN` lưới N hàng.
fn shapes(c: &Ctx, leaves: &[Vec<usize>], main_area: Rect) -> Vec<(String, Node)> {
    let k = leaves.len();
    let leaf = |i: usize| Node::leaf(leaves[i].clone());
    let id = |s: &str| format!("m{k}{s}");
    let key = |s: &str| format!("{}m{k}{s}", c.o);
    if k == 1 {
        return vec![(id(""), leaf(0))];
    }
    let cols = || Node::split(true, key("c"), (0..k).map(leaf).collect());
    let rows = || Node::split(false, key("v"), (0..k).map(leaf).collect());
    let lead = |across: bool| {
        let s = if across { "h" } else { "t" };
        let rest = Node::split(!across, format!("{}.s", key(s)), (1..k).map(leaf).collect());
        Node::split(across, key(s), vec![leaf(0), rest])
    };
    let rows_of = |r: usize| {
        let s = format!("r{r}");
        (id(&s), grid(leaves, r, &key(&s)))
    };
    if !c.opt.smart_shape {
        let aspect = main_area.w as f64 / main_area.h.max(1) as f64;
        return vec![match k {
            2 if c.land => (id("c"), cols()),
            2 => (id("v"), rows()),
            3 if aspect >= 2.1 => (id("c"), cols()),
            3 if c.land => (id("h"), lead(true)),
            3 => (id("t"), lead(false)),
            _ => match best_rows(main_area, k, c.opt.gap) {
                1 => (id("c"), cols()),
                r if r >= k => (id("v"), rows()),
                r => rows_of(r),
            },
        }];
    }
    let mut v = Vec::new();
    if k <= 5 {
        v.push((id("c"), cols()));
    }
    if k <= 4 {
        v.push((id("v"), rows()));
    }
    if k >= 3 {
        v.push((id("h"), lead(true)));
        v.push((id("t"), lead(false)));
    }
    if k >= 4 {
        for r in 2..k.min(5) {
            v.push(rows_of(r));
        }
    }
    v
}

/// Tiny preference between equal scores, so the result never flips at random.
/// Ưu tiên rất nhỏ giữa các kiểu bằng điểm, để kết quả không đổi qua lại ngẫu nhiên.
fn bias(id: &str) -> f64 {
    let kind = id
        .trim_start_matches('m')
        .trim_start_matches(|ch: char| ch.is_ascii_digit());
    match kind.chars().next() {
        Some('c') | None => 0.0,
        Some('h') => 0.01,
        Some('r') => 0.02,
        Some('t') => 0.03,
        _ => 0.04,
    }
}

/// Lower is better: cells narrower or shorter than an app's comfortable size, cells under a known
/// minimum size, odd proportions, and important apps short of their share all cost points.
/// Càng thấp càng tốt: ô hẹp hoặc thấp hơn cỡ dễ dùng của ứng dụng, ô nhỏ hơn mức tối thiểu đã
/// biết, tỉ lệ khung lệch, và ứng dụng quan trọng bị thiếu phần đều bị trừ điểm.
fn score(root: &Node, c: &Ctx) -> f64 {
    let mut cells = Vec::new();
    root.cells(&mut cells);
    let wants: Vec<_> = cells
        .iter()
        .map(|(i, _)| want(c.tiles[*i].kind, c.tiles[*i].role, c.opt.scale))
        .collect();
    let area = |r: &Rect| r.w.max(0) as f64 * r.h.max(0) as f64;
    let total_area: f64 = cells.iter().map(|(_, r)| area(r)).sum::<f64>().max(1.0);
    let total_weight: f64 = wants.iter().map(|w| w.weight).sum::<f64>().max(1e-9);
    let mut cost = 0.0;
    for ((i, r), w) in cells.iter().zip(&wants) {
        let t = &c.tiles[*i];
        let dw = (1.0 - r.w as f64 / w.w).max(0.0);
        let dh = (1.0 - r.h as f64 / w.h).max(0.0);
        cost += w.weight * 3.0 * (dw * dw + dh * dh);
        if t.min_w > r.w + 2 {
            cost += 2.0 + 6.0 * (t.min_w - r.w) as f64 / t.min_w as f64;
        }
        if t.min_h > r.h + 2 {
            cost += 2.0 + 6.0 * (t.min_h - r.h) as f64 / t.min_h as f64;
        }
        let aspect = r.w.max(1) as f64 / r.h.max(1) as f64;
        cost += 0.22 * (aspect / w.aspect).ln().abs();
        let short = (w.weight / total_weight - area(r) / total_area).max(0.0);
        cost += 1.5 * short * short;
    }
    cost
}

/// Every cell at least half the comfortable size of its windows.
/// Mọi ô ít nhất bằng nửa cỡ dễ dùng của các cửa sổ trong đó.
fn roomy(root: &Node, c: &Ctx) -> bool {
    let mut cells = Vec::new();
    root.cells(&mut cells);
    cells.iter().all(|(i, r)| {
        let w = want(c.tiles[*i].kind, c.tiles[*i].role, c.opt.scale);
        r.w as f64 >= 0.5 * w.w && r.h as f64 >= 0.5 * w.h
    })
}

/// Share of the area given to the side column (landscape) or bottom row (portrait).
/// Phần màn hình dành cho cột ứng dụng phụ (màn ngang) hoặc hàng dưới (màn dọc).
fn side_share(c: &Ctx, sides: &[usize]) -> f64 {
    if !c.opt.smart_ratio {
        return if c.land { 0.24 } else { 0.3 };
    }
    if c.land {
        let wide = sides
            .iter()
            .map(|&i| want(c.tiles[i].kind, Role::Side, c.opt.scale).w)
            .fold(0.0, f64::max);
        (wide / (c.area.w.max(1) as f64)).clamp(0.16, 0.36)
    } else {
        (560.0 * c.opt.scale / c.area.h.max(1) as f64).clamp(0.2, 0.36)
    }
}

/// Side apps stacked in their column; when the column runs out of room the rest share the last cell.
/// Ứng dụng phụ chồng trong cột của chúng; hết chỗ thì phần còn lại dùng chung ô cuối.
fn side_tree(c: &Ctx, sides: &[usize]) -> Option<Node> {
    if sides.is_empty() {
        return None;
    }
    let cross = if c.land { c.area.h } else { c.area.w };
    let room = 300.0 * c.opt.scale + c.opt.gap as f64;
    let fit = (((cross + c.opt.gap) as f64 / room).floor() as usize).clamp(1, 4);
    let cells = sides.len().min(fit);
    let mut kids: Vec<Node> = sides[..cells - 1]
        .iter()
        .map(|&i| Node::leaf(vec![i]))
        .collect();
    kids.push(Node::leaf(sides[cells - 1..].to_vec()));
    Some(Node::split(!c.land, format!("{}s{cells}", c.o), kids))
}

fn choose(c: &Ctx, mains: &[usize], sides: &[usize], prefer: Option<&str>) -> Chosen {
    let n = mains.len();
    let auto = c.opt.max_tiles == 0;
    let cap = if auto {
        n.min(6)
    } else {
        n.min(c.opt.max_tiles)
    }
    .max(1);
    let side = side_tree(c, sides);
    let share = side_share(c, sides);
    let main_area = if side.is_none() {
        c.area
    } else if c.land {
        Rect::new(
            c.area.x,
            c.area.y,
            (c.area.w as f64 * (1.0 - share)) as i32,
            c.area.h,
        )
    } else {
        Rect::new(
            c.area.x,
            c.area.y,
            c.area.w,
            (c.area.h as f64 * (1.0 - share)) as i32,
        )
    };
    let mut k = cap;
    loop {
        let mut leaves: Vec<Vec<usize>> = mains[..k - 1].iter().map(|&i| vec![i]).collect();
        leaves.push(mains[k - 1..].to_vec());
        let mut cands: Vec<(String, Node, f64)> = shapes(c, &leaves, main_area)
            .into_iter()
            .map(|(id, main)| {
                let mut root = match &side {
                    Some(s) => {
                        Node::split(c.land, format!("{}side", c.o), vec![main, s.clone()])
                    }
                    None => main,
                };
                root.finish(c.tiles, c.opt.scale, c.opt.smart_ratio);
                if side.is_some() {
                    root.def = vec![1.0 - share, share];
                }
                root.assign(c.area, c.opt.gap, c.weights, c.tiles, c.opt.respect_min);
                let s = score(&root, c) + bias(&id);
                (id, root, s)
            })
            .collect();
        cands.sort_by(|a, b| a.2.total_cmp(&b.2));
        if auto && k > 1 && !roomy(&cands[0].1, c) {
            k -= 1;
            continue;
        }
        let alternatives: Vec<String> = cands.iter().map(|x| x.0.clone()).collect();
        let pick = prefer
            .and_then(|p| cands.iter().position(|x| x.0 == p))
            .unwrap_or(0);
        let (shape, root, score) = cands.swap_remove(pick);
        return Chosen {
            root,
            shape,
            score,
            alternatives,
        };
    }
}

/// Reorder one group so that each window lands in the cell nearest to where it is now. Windows
/// without a position (just opened) take whatever cell is left.
/// Xếp lại một nhóm để mỗi cửa sổ vào ô gần chỗ nó đang đứng nhất. Cửa sổ chưa có vị trí (vừa mở)
/// nhận ô còn lại.
fn match_group(tiles: &[Tile], group: &[usize], rect_of: &dyn Fn(usize) -> Rect) -> Vec<usize> {
    let n = group.len();
    if n < 2 || group.iter().all(|&i| tiles[i].now.is_none()) {
        return group.to_vec();
    }
    let slots: Vec<(f64, f64)> = group.iter().map(|&i| rect_of(i).center()).collect();
    // cost[p][j]: window at position p goes to slot j. / cost[p][j]: cửa sổ ở vị trí p vào ô j.
    let cost: Vec<Vec<f64>> = (0..n)
        .map(|p| {
            (0..n)
                .map(|j| {
                    let far = match tiles[group[p]].now {
                        Some(f) => {
                            let (fx, fy) = f.center();
                            (fx - slots[j].0).abs() + (fy - slots[j].1).abs()
                        }
                        None => 0.0,
                    };
                    far + 1e-3 * (p as f64 - j as f64).abs()
                })
                .collect()
        })
        .collect();
    let mut assign = vec![usize::MAX; n]; // slot -> position / ô -> vị trí
    if n <= 7 {
        fn dfs(
            j: usize,
            cost: &[Vec<f64>],
            used: &mut [bool],
            cur: &mut Vec<usize>,
            acc: f64,
            best: &mut (f64, Vec<usize>),
        ) {
            if acc >= best.0 {
                return;
            }
            if j == cost.len() {
                *best = (acc, cur.clone());
                return;
            }
            for p in 0..cost.len() {
                if !used[p] {
                    used[p] = true;
                    cur.push(p);
                    dfs(j + 1, cost, used, cur, acc + cost[p][j], best);
                    cur.pop();
                    used[p] = false;
                }
            }
        }
        let mut best = (f64::INFINITY, Vec::new());
        dfs(0, &cost, &mut vec![false; n], &mut Vec::new(), 0.0, &mut best);
        assign = best.1;
    } else {
        let mut used = vec![false; n];
        for (j, slot) in assign.iter_mut().enumerate() {
            let p = (0..n)
                .filter(|p| !used[*p])
                .min_by(|a, b| cost[*a][j].total_cmp(&cost[*b][j]))
                .unwrap();
            used[p] = true;
            *slot = p;
        }
    }
    assign.into_iter().map(|p| group[p]).collect()
}

fn refit(tiles: &[Tile], root: &Node, mains: &[usize], sides: &[usize]) -> (Vec<usize>, Vec<usize>) {
    let mut cells = Vec::new();
    root.cells(&mut cells);
    let rect_of = |i: usize| {
        cells
            .iter()
            .find(|(t, _)| *t == i)
            .map(|(_, r)| *r)
            .unwrap_or_default()
    };
    // Main-role apps stay ahead of normal ones. / Ứng dụng vai trò chính vẫn đứng trước ứng dụng thường.
    let lead = mains
        .iter()
        .take_while(|&&i| tiles[i].role == Role::Main)
        .count();
    let mut m = match_group(tiles, &mains[..lead], &rect_of);
    m.extend(match_group(tiles, &mains[lead..], &rect_of));
    (m, match_group(tiles, sides, &rect_of))
}

/// Lay out `tiles` (given in cell order) inside `area`, which already excludes the outer gap.
/// `prefs` holds the shape the user picked for a given `sig`. `fit` = the set of windows changed,
/// so windows may change cells to move as little as possible.
/// Chia `tiles` (đưa vào theo thứ tự ô) trong `area`, vùng đã trừ khoảng cách ngoài. `prefs` giữ
/// kiểu chia người dùng đã chọn cho từng `sig`. `fit` = tập cửa sổ vừa đổi, nên cửa sổ được phép
/// đổi ô để di chuyển ít nhất.
pub fn plan(
    tiles: &[Tile],
    area: Rect,
    opt: &Options,
    weights: &Weights,
    prefs: &BTreeMap<String, String>,
    fit: bool,
) -> Option<Plan> {
    if tiles.is_empty() || area.w <= 0 || area.h <= 0 {
        return None;
    }
    let land = area.w >= area.h;
    let c = Ctx {
        tiles,
        area,
        land,
        o: if land { "L:" } else { "P:" },
        opt,
        weights,
    };
    let of = |role: Role| (0..tiles.len()).filter(move |&i| tiles[i].role == role);
    let mut mains: Vec<usize> = of(Role::Main)
        .chain(of(Role::Normal))
        .chain(of(Role::Float))
        .collect();
    let mut sides: Vec<usize> = of(Role::Side).collect();
    if mains.is_empty() {
        mains = std::mem::take(&mut sides);
    }
    let sig = format!("{}m{}s{}", c.o, mains.len(), sides.len());
    let mut chosen = choose(&c, &mains, &sides, prefs.get(&sig).map(String::as_str));
    if fit && opt.keep_position {
        let (m2, s2) = refit(tiles, &chosen.root, &mains, &sides);
        if m2 != mains || s2 != sides {
            let keep = chosen.shape.clone();
            mains = m2;
            sides = s2;
            chosen = choose(&c, &mains, &sides, Some(&keep));
        }
    }
    let mut cells = Vec::new();
    chosen.root.cells(&mut cells);
    let mut order = mains;
    order.extend(sides);
    Some(Plan {
        root: chosen.root,
        shape: chosen.shape,
        sig,
        order,
        cells,
        alternatives: chosen.alternatives,
        score: chosen.score,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: Rect = Rect::new(8, 8, 2544, 1376); // 2560x1392 work area, gap 8
    const TALL: Rect = Rect::new(8, 8, 1064, 1864); // portrait / màn dọc
    const ULTRA: Rect = Rect::new(8, 8, 3424, 1376); // 3440x1440
    const LAPTOP: Rect = Rect::new(8, 8, 1350, 664); // 1366x720

    fn tiles(apps: &[&str]) -> Vec<Tile> {
        apps.iter()
            .enumerate()
            .map(|(i, a)| Tile::new(i as isize + 1, a, crate::profiles::default_role(a)))
            .collect()
    }

    fn run(ts: &[Tile], area: Rect, opt: &Options) -> Plan {
        plan(ts, area, opt, &Weights::new(), &BTreeMap::new(), true).unwrap()
    }

    fn cell(p: &Plan, tile: usize) -> Rect {
        p.cells.iter().find(|c| c.0 == tile).unwrap().1
    }

    /// Cells stay inside the area and never overlap (stacked windows share one cell).
    /// Các ô nằm trong vùng và không đè nhau (cửa sổ xếp chồng dùng chung một ô).
    fn check(p: &Plan, n: usize, area: Rect) {
        assert_eq!(p.cells.len(), n);
        let mut seen: Vec<usize> = p.cells.iter().map(|c| c.0).collect();
        seen.sort();
        assert_eq!(seen, (0..n).collect::<Vec<_>>());
        let mut order = p.order.clone();
        order.sort();
        assert_eq!(order, (0..n).collect::<Vec<_>>());
        for (i, a) in p.cells.iter().enumerate() {
            let r = a.1;
            assert!(r.w > 0 && r.h > 0, "{r:?}");
            assert!(
                r.x >= area.x && r.y >= area.y && r.right() <= area.right() && r.bottom() <= area.bottom(),
                "{r:?} outside {area:?}"
            );
            for b in &p.cells[i + 1..] {
                let o = b.1;
                let apart = r.right() <= o.x || o.right() <= r.x || r.bottom() <= o.y || o.bottom() <= r.y;
                assert!(apart || r == o, "{r:?} overlaps {o:?}");
            }
        }
    }

    #[test]
    fn two_alike_split_evenly_side_by_side() {
        let ts = tiles(&["chrome.exe", "msedge.exe"]);
        let p = run(&ts, WIDE, &Options::default());
        check(&p, 2, WIDE);
        assert_eq!(p.shape, "m2c");
        assert!((cell(&p, 0).w - cell(&p, 1).w).abs() <= 1);
        // Portrait monitor: stacked. / Màn dọc: chồng lên nhau.
        let p = run(&ts, TALL, &Options::default());
        check(&p, 2, TALL);
        assert_eq!(p.shape, "m2v");
    }

    #[test]
    fn ratio_follows_the_kind_of_app() {
        let ts = tiles(&["code.exe", "windowsterminal.exe"]);
        let p = run(&ts, WIDE, &Options::default());
        check(&p, 2, WIDE);
        assert!(cell(&p, 0).w > cell(&p, 1).w * 2, "{:?}", p.cells);
        // Even split when the option is off. / Chia đều khi tắt lựa chọn.
        let even = Options {
            smart_ratio: false,
            ..Options::default()
        };
        let p = run(&ts, WIDE, &even);
        assert!((cell(&p, 0).w - cell(&p, 1).w).abs() <= 1);
        // A main-role app takes most of the screen. / Ứng dụng vai trò chính lấy phần lớn màn hình.
        let ts = tiles(&["acad.exe", "chrome.exe"]);
        let p = run(&ts, WIDE, &Options::default());
        assert!(cell(&p, 0).w as f64 > WIDE.w as f64 * 0.65);
    }

    #[test]
    fn chat_goes_to_a_narrow_column_on_the_right() {
        let ts = tiles(&["zalo.exe", "chrome.exe", "code.exe"]);
        let p = run(&ts, WIDE, &Options::default());
        check(&p, 3, WIDE);
        let zalo = cell(&p, 0);
        assert_eq!(zalo.right(), WIDE.right());
        assert_eq!(zalo.h, WIDE.h);
        assert!(zalo.w >= 400 && zalo.w <= 520, "{zalo:?}");
        assert_eq!(p.sig, "L:m2s1");
        // Only side apps open: they use the whole screen. / Chỉ có ứng dụng phụ: dùng cả màn hình.
        let p = run(&tiles(&["zalo.exe", "telegram.exe"]), WIDE, &Options::default());
        check(&p, 2, WIDE);
        assert_eq!(p.sig, "L:m2s0");
    }

    #[test]
    fn three_windows_pick_the_shape_by_screen() {
        let ts = tiles(&["chrome.exe", "msedge.exe", "firefox.exe"]);
        assert_eq!(run(&ts, WIDE, &Options::default()).shape, "m3h");
        assert_eq!(run(&ts, ULTRA, &Options::default()).shape, "m3c");
        assert_eq!(run(&ts, TALL, &Options::default()).shape, "m3v");
        // Editor, browser, terminal: editor on the left, terminal small at the bottom right.
        // Soạn mã, trình duyệt, dòng lệnh: soạn mã bên trái, dòng lệnh nhỏ ở góc dưới phải.
        let ts = tiles(&["code.exe", "chrome.exe", "windowsterminal.exe"]);
        let p = run(&ts, WIDE, &Options::default());
        check(&p, 3, WIDE);
        assert_eq!(p.shape, "m3h");
        let (code, chrome, term) = (cell(&p, 0), cell(&p, 1), cell(&p, 2));
        assert_eq!(code.h, WIDE.h);
        assert!(term.y > chrome.y && term.h < chrome.h, "{:?}", p.cells);
        assert!(term.h >= 300);
    }

    #[test]
    fn four_windows_make_a_grid() {
        let ts = tiles(&["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe"]);
        let p = run(&ts, WIDE, &Options::default());
        check(&p, 4, WIDE);
        assert_eq!(p.shape, "m4r2");
        assert!(p.alternatives.len() >= 4);
        assert_eq!(p.alternatives[0], "m4r2");
    }

    #[test]
    fn classic_mode_matches_version_one() {
        let classic = Options {
            smart_shape: false,
            smart_ratio: false,
            keep_position: false,
            ..Options::default()
        };
        let apps = ["a.exe", "b.exe", "c.exe", "d.exe", "e.exe"];
        let shape = |n: usize, area: Rect| run(&tiles(&apps[..n]), area, &classic).shape;
        assert_eq!(shape(2, WIDE), "m2c");
        assert_eq!(shape(2, TALL), "m2v");
        assert_eq!(shape(3, WIDE), "m3h");
        assert_eq!(shape(3, ULTRA), "m3c");
        assert_eq!(shape(3, TALL), "m3t");
        assert_eq!(shape(4, WIDE), "m4r2");
        assert_eq!(shape(5, WIDE), "m5r2");
        let p = run(&tiles(&apps[..5]), WIDE, &classic);
        check(&p, 5, WIDE);
        assert_eq!(p.alternatives.len(), 1);
        // Upper row has two wide cells, lower row three. / Hàng trên hai ô rộng, hàng dưới ba ô.
        assert!(cell(&p, 0).w > cell(&p, 2).w);
        // Side column keeps the 24% of version 1.0. / Cột phụ giữ 24% như bản 1.0.
        let ts = tiles(&["zalo.exe", "chrome.exe"]);
        let p = run(&ts, WIDE, &classic);
        assert!((cell(&p, 0).w as f64 / WIDE.w as f64 - 0.24).abs() < 0.01);
    }

    #[test]
    fn too_many_windows_share_the_last_cell() {
        let apps = ["chrome.exe"; 9];
        let ts = tiles(&apps);
        let p = run(&ts, LAPTOP, &Options::default());
        check(&p, 9, LAPTOP);
        let mut distinct: Vec<Rect> = p.cells.iter().map(|c| c.1).collect();
        distinct.dedup();
        distinct.sort_by_key(|r| (r.x, r.y));
        distinct.dedup();
        assert!(distinct.len() <= 4, "{} cells", distinct.len());
        assert!(distinct.iter().all(|r| r.w >= 480 && r.h >= 300), "{distinct:?}");
        // A fixed limit. / Giới hạn cố định.
        let three = Options {
            max_tiles: 3,
            ..Options::default()
        };
        let p = run(&ts, WIDE, &three);
        check(&p, 9, WIDE);
        assert_eq!(&p.shape[..2], "m3");
        assert_eq!(cell(&p, 2), cell(&p, 8));
        // No limit. / Không giới hạn.
        let all = Options {
            max_tiles: 99,
            ..Options::default()
        };
        let p = run(&ts, WIDE, &all);
        check(&p, 9, WIDE);
        assert_eq!(&p.shape[..2], "m9");
    }

    #[test]
    fn windows_go_to_the_nearest_cell() {
        let mut ts = tiles(&["chrome.exe", "msedge.exe"]);
        // Edge is on the left half now, Chrome on the right. / Edge đang ở nửa trái, Chrome ở nửa phải.
        ts[0].now = Some(Rect::new(1400, 100, 900, 800));
        ts[1].now = Some(Rect::new(50, 100, 900, 800));
        let p = run(&ts, WIDE, &Options::default());
        check(&p, 2, WIDE);
        assert!(cell(&p, 1).x < cell(&p, 0).x);
        assert_eq!(p.order, vec![1, 0]);
        // Option off: keep the given order. / Tắt lựa chọn: giữ thứ tự đưa vào.
        let fixed = Options {
            keep_position: false,
            ..Options::default()
        };
        assert_eq!(run(&ts, WIDE, &fixed).order, vec![0, 1]);
        // Same place for everyone (all maximized): keep the order. / Cùng một chỗ (đều phóng to): giữ thứ tự.
        ts[0].now = Some(WIDE);
        ts[1].now = Some(WIDE);
        assert_eq!(run(&ts, WIDE, &Options::default()).order, vec![0, 1]);
        // Not asked to fit: keep the order. / Không yêu cầu xếp theo vị trí: giữ thứ tự.
        ts[0].now = Some(Rect::new(1400, 100, 900, 800));
        ts[1].now = Some(Rect::new(50, 100, 900, 800));
        let p = plan(&ts, WIDE, &Options::default(), &Weights::new(), &BTreeMap::new(), false).unwrap();
        assert_eq!(p.order, vec![0, 1]);
    }

    #[test]
    fn a_new_window_takes_the_free_cell_and_the_rest_stay() {
        // Three browsers already tiled as lead + stack; a fourth opens.
        // Ba trình duyệt đã xếp kiểu ô đầu + cột; cửa sổ thứ tư vừa mở.
        let mut ts = tiles(&["chrome.exe", "msedge.exe", "firefox.exe"]);
        let before = run(&ts, WIDE, &Options::default());
        for (i, t) in ts.iter_mut().enumerate() {
            t.now = Some(cell(&before, i));
        }
        ts.push(Tile::new(9, "brave.exe", Role::Normal));
        let after = run(&ts, WIDE, &Options::default());
        check(&after, 4, WIDE);
        // Nobody crosses the screen: each old window keeps its side.
        // Không ai phải băng ngang màn hình: mỗi cửa sổ cũ vẫn ở phía của nó.
        for i in 0..3 {
            let (was, is) = (cell(&before, i), cell(&after, i));
            assert_eq!(was.x < 1000, is.x < 1000, "window {i}: {was:?} -> {is:?}");
        }
        // Running it again from the new positions changes nothing.
        // Chạy lại từ vị trí mới thì không đổi gì.
        for (i, t) in ts.iter_mut().enumerate() {
            t.now = Some(cell(&after, i));
        }
        let again = run(&ts, WIDE, &Options::default());
        let place = |p: &Plan| (0..4).map(|i| cell(p, i)).collect::<Vec<_>>();
        assert_eq!(place(&again), place(&after));
    }

    #[test]
    fn main_role_apps_keep_the_lead_cell() {
        let mut ts = tiles(&["chrome.exe", "acad.exe", "msedge.exe"]);
        ts[0].now = Some(Rect::new(0, 0, 1200, 1300));
        ts[1].now = Some(Rect::new(1300, 0, 1200, 600));
        ts[2].now = Some(Rect::new(1300, 700, 1200, 600));
        let p = run(&ts, WIDE, &Options::default());
        check(&p, 3, WIDE);
        assert_eq!(p.order[0], 1);
        assert_eq!(cell(&p, 1).x, WIDE.x);
    }

    #[test]
    fn a_chosen_shape_is_remembered() {
        let ts = tiles(&["chrome.exe", "msedge.exe", "firefox.exe"]);
        let mut prefs = BTreeMap::new();
        let first = plan(&ts, WIDE, &Options::default(), &Weights::new(), &prefs, true).unwrap();
        assert!(first.alternatives.contains(&"m3c".to_string()));
        prefs.insert(first.sig.clone(), "m3c".to_string());
        let second = plan(&ts, WIDE, &Options::default(), &Weights::new(), &prefs, true).unwrap();
        assert_eq!(second.shape, "m3c");
        check(&second, 3, WIDE);
        // A shape that does not exist for this count is ignored. / Kiểu không có cho số cửa sổ này thì bỏ qua.
        prefs.insert(first.sig.clone(), "m7r2".to_string());
        let third = plan(&ts, WIDE, &Options::default(), &Weights::new(), &prefs, true).unwrap();
        assert_eq!(third.shape, first.shape);
    }

    #[test]
    fn a_known_minimum_size_changes_the_plan() {
        let mut ts = tiles(&["zalo.exe", "chrome.exe"]);
        let narrow = run(&ts, WIDE, &Options::default());
        assert!(cell(&narrow, 0).w < 800);
        ts[0].min_w = 800;
        let p = run(&ts, WIDE, &Options::default());
        check(&p, 2, WIDE);
        assert!(cell(&p, 0).w >= 800);
        assert_eq!(cell(&p, 0).right(), WIDE.right());
    }

    #[test]
    fn every_mix_stays_inside_the_screen() {
        let pool = [
            "code.exe", "chrome.exe", "zalo.exe", "acad.exe", "windowsterminal.exe", "explorer.exe",
            "excel.exe", "spotify.exe", "x.exe", "telegram.exe", "vlc.exe", "winword.exe",
        ];
        for area in [WIDE, TALL, ULTRA, LAPTOP] {
            for scale in [1.0, 1.5] {
                for n in 1..=pool.len() {
                    for start in 0..pool.len() {
                        let apps: Vec<&str> = (0..n).map(|i| pool[(start + i * 5) % pool.len()]).collect();
                        let mut ts = tiles(&apps);
                        for (i, t) in ts.iter_mut().enumerate() {
                            if i % 3 == 0 {
                                t.now = Some(Rect::new(area.x + (i as i32 * 137) % 900, area.y + (i as i32 * 71) % 500, 640, 480));
                            }
                            if i % 4 == 1 {
                                t.min_w = 500;
                                t.min_h = 300;
                            }
                        }
                        for smart in [true, false] {
                            let opt = Options {
                                scale,
                                smart_shape: smart,
                                ..Options::default()
                            };
                            let p = run(&ts, area, &opt);
                            check(&p, n, area);
                        }
                    }
                }
            }
        }
        assert!(plan(&[], WIDE, &Options::default(), &Weights::new(), &BTreeMap::new(), true).is_none());
    }
}
