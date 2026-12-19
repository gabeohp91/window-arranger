//! A layout is a tree: each node splits its area into side-by-side or stacked cells with its own
//! ratios. Dragging a window edge changes the ratio of exactly that divider.
//! Bố cục là một cây: mỗi nút chia vùng của nó thành các ô cạnh nhau hoặc chồng nhau theo tỉ lệ
//! riêng. Kéo cạnh cửa sổ = đổi tỉ lệ của đúng đường chia đó.

use std::collections::BTreeMap;

use crate::profiles::want;
use crate::{Rect, Tile};

/// Learned ratios, by node key. Values are stored in the node's canonical (sorted) order, so a
/// ratio follows the app, not the position.
/// Tỉ lệ đã học, theo khoá của nút. Giá trị lưu theo thứ tự chuẩn (đã sắp) của nút, nên tỉ lệ đi
/// theo ứng dụng chứ không theo vị trí.
pub type Weights = BTreeMap<String, Vec<f64>>;

#[derive(Clone, Debug, Default)]
pub struct Node {
    /// Tile indexes of a leaf; more than one = windows stacked in the same cell. Empty for a split.
    /// Chỉ số cửa sổ của nút lá; nhiều hơn một = các cửa sổ xếp chồng trong cùng một ô. Rỗng với nút chia.
    pub leaf: Vec<usize>,
    /// true: children side by side; false: stacked top to bottom.
    /// true: con xếp cạnh nhau; false: chồng từ trên xuống.
    pub across: bool,
    /// Shape part of the key, e.g. `L:m3h`. / Phần hình dạng của khoá, vd `L:m3h`.
    pub shape: String,
    /// Shape plus the apps inside, e.g. `L:m2c|chrome.exe/code.exe`.
    /// Hình dạng kèm các ứng dụng bên trong, vd `L:m2c|chrome.exe/code.exe`.
    pub key: String,
    /// perm[i] = canonical position of child i. / perm[i] = vị trí chuẩn của con thứ i.
    pub perm: Vec<usize>,
    /// Default ratios, in child order. / Tỉ lệ mặc định, theo thứ tự con.
    pub def: Vec<f64>,
    pub kids: Vec<Node>,
    pub rect: Rect,
}

/// What a subtree asks for along each axis. / Phần một nhánh cây đòi theo từng chiều.
struct Demand {
    combo: String,
    w: f64,
    h: f64,
}

/// Turn demands into ratios, never letting a cell fall under 40% of an equal share.
/// Đổi nhu cầu thành tỉ lệ, không để ô nào nhỏ hơn 40% phần chia đều.
fn soften(along: &[f64]) -> Vec<f64> {
    let k = along.len();
    let floor = 0.4 / k as f64;
    let sum: f64 = along.iter().sum();
    let mut r: Vec<f64> = along
        .iter()
        .map(|a| if sum > 0.0 { a / sum } else { 1.0 / k as f64 })
        .collect();
    for _ in 0..6 {
        for x in &mut r {
            *x = x.max(floor);
        }
        let s: f64 = r.iter().sum();
        for x in &mut r {
            *x /= s;
        }
    }
    r
}

/// Grow the cells that are under their minimum, taking the pixels from cells with slack.
/// Nới các ô đang nhỏ hơn mức tối thiểu, lấy pixel từ các ô còn dư.
fn fit_mins(sizes: &mut [i32], mins: &[i32], total: i32) {
    if mins.iter().sum::<i32>() > total {
        return; // cannot satisfy everyone: keep the ratios / không thể vừa hết: giữ tỉ lệ
    }
    let mut need = 0;
    for (s, m) in sizes.iter_mut().zip(mins) {
        if *s < *m {
            need += *m - *s;
            *s = *m;
        }
    }
    while need > 0 {
        let slack: i32 = sizes.iter().zip(mins).map(|(s, m)| (*s - *m).max(0)).sum();
        if slack <= 0 {
            return;
        }
        let mut taken = 0;
        for (s, m) in sizes.iter_mut().zip(mins) {
            let have = (*s - *m).max(0);
            let take = ((need as i64 * have as i64) / slack as i64) as i32;
            *s -= take;
            taken += take;
        }
        if taken == 0 {
            // Rounding left a few pixels: take them one by one. / Làm tròn còn dư vài pixel: lấy từng pixel.
            for (s, m) in sizes.iter_mut().zip(mins) {
                if need - taken > 0 && *s > *m {
                    *s -= 1;
                    taken += 1;
                }
            }
        }
        need -= taken;
    }
}

/// Move the divider between cell `a` and `a + 1` by `d` pixels; each cell keeps at least 10%.
/// Dịch đường chia giữa ô `a` và `a + 1` một đoạn `d` pixel; mỗi ô giữ tối thiểu 10%.
fn shift(px: &mut [f64], a: usize, d: f64, total: f64) {
    let min = total * 0.1;
    let d = d.min(px[a + 1] - min).max(min - px[a]);
    px[a] += d;
    px[a + 1] -= d;
}

impl Node {
    pub fn leaf(tiles: Vec<usize>) -> Node {
        Node {
            leaf: tiles,
            ..Default::default()
        }
    }

    /// A split of one child is that child. / Nút chia chỉ có một con thì chính là con đó.
    pub fn split(across: bool, shape: impl Into<String>, mut kids: Vec<Node>) -> Node {
        if kids.len() == 1 {
            return kids.remove(0);
        }
        Node {
            across,
            shape: shape.into(),
            kids,
            ..Default::default()
        }
    }

    pub fn is_leaf(&self) -> bool {
        self.kids.is_empty()
    }

    /// Fill in keys and default ratios, bottom-up. `by_kind` = ratios follow what each app needs;
    /// otherwise every split is even.
    /// Điền khoá và tỉ lệ mặc định, từ lá lên. `by_kind` = tỉ lệ theo nhu cầu từng ứng dụng;
    /// không thì chia đều.
    pub fn finish(&mut self, tiles: &[Tile], scale: f64, by_kind: bool) {
        self.demand(tiles, scale, by_kind);
    }

    fn demand(&mut self, tiles: &[Tile], scale: f64, by_kind: bool) -> Demand {
        if self.is_leaf() {
            let mut d = Demand {
                combo: String::new(),
                w: 0.0,
                h: 0.0,
            };
            for (n, &i) in self.leaf.iter().enumerate() {
                let t = &tiles[i];
                let wt = want(t.kind, t.role, scale);
                d.w = d.w.max(wt.w * wt.weight);
                d.h = d.h.max(wt.h * wt.weight);
                if n == 0 {
                    d.combo = t.app.clone();
                }
            }
            if self.leaf.len() > 1 {
                d.combo.push('*');
            }
            return d;
        }
        let ds: Vec<Demand> = self
            .kids
            .iter_mut()
            .map(|k| k.demand(tiles, scale, by_kind))
            .collect();
        let k = ds.len();
        let mut sorted: Vec<usize> = (0..k).collect();
        sorted.sort_by(|&a, &b| ds[a].combo.cmp(&ds[b].combo));
        self.perm = vec![0; k];
        for (pos, &i) in sorted.iter().enumerate() {
            self.perm[i] = pos;
        }
        let names: Vec<&str> = sorted.iter().map(|&i| ds[i].combo.as_str()).collect();
        self.key = format!("{}|{}", self.shape, names.join("/"));
        let along: Vec<f64> = ds
            .iter()
            .map(|d| if self.across { d.w } else { d.h })
            .collect();
        self.def = if by_kind {
            soften(&along)
        } else {
            vec![1.0 / k as f64; k]
        };
        let (sum_w, max_w) = ds.iter().fold((0.0, 0.0f64), |a, d| (a.0 + d.w, a.1.max(d.w)));
        let (sum_h, max_h) = ds.iter().fold((0.0, 0.0f64), |a, d| (a.0 + d.h, a.1.max(d.h)));
        Demand {
            combo: format!("({})", names.join(",")),
            w: if self.across { sum_w } else { max_w },
            h: if self.across { max_h } else { sum_h },
        }
    }

    /// Ratios of the children (sum = 1): learned if any, otherwise the defaults.
    /// Tỉ lệ của các con (tổng = 1): đã học thì dùng, chưa thì theo mặc định.
    pub fn ratios(&self, weights: &Weights) -> Vec<f64> {
        let k = self.kids.len();
        let mut r: Vec<f64> = match weights.get(&self.key) {
            Some(v)
                if v.len() == k
                    && self.perm.len() == k
                    && v.iter().all(|x| x.is_finite() && *x > 0.0) =>
            {
                (0..k).map(|i| v[self.perm[i]]).collect()
            }
            _ if self.def.len() == k => self.def.clone(),
            _ => vec![1.0; k],
        };
        let s: f64 = r.iter().sum();
        for x in &mut r {
            *x /= s;
        }
        r
    }

    /// Remember ratios given in child order. / Nhớ tỉ lệ đưa vào theo thứ tự con.
    pub fn store(&self, weights: &mut Weights, by_child: &[f64]) {
        if by_child.len() != self.perm.len() {
            return;
        }
        let mut v = vec![0.0; by_child.len()];
        for (i, x) in by_child.iter().enumerate() {
            v[self.perm[i]] = (x * 10000.0).round() / 10000.0;
        }
        weights.insert(self.key.clone(), v);
    }

    /// Smallest size this subtree can take without any window overlapping its neighbour.
    /// Cỡ nhỏ nhất nhánh này nhận được mà không cửa sổ nào đè sang ô bên cạnh.
    pub fn min_size(&self, tiles: &[Tile], gap: i32) -> (i32, i32) {
        if self.is_leaf() {
            return self.leaf.iter().fold((0, 0), |m, &i| {
                (m.0.max(tiles[i].min_w), m.1.max(tiles[i].min_h))
            });
        }
        let gaps = gap * (self.kids.len() as i32 - 1);
        let (mut w, mut h) = if self.across { (gaps, 0) } else { (0, gaps) };
        for kid in &self.kids {
            let (kw, kh) = kid.min_size(tiles, gap);
            if self.across {
                w += kw;
                h = h.max(kh);
            } else {
                w = w.max(kw);
                h += kh;
            }
        }
        (w, h)
    }

    /// Give every node its rectangle. / Gán khung cho mọi nút.
    pub fn assign(
        &mut self,
        r: Rect,
        gap: i32,
        weights: &Weights,
        tiles: &[Tile],
        respect_min: bool,
    ) {
        self.rect = r;
        if self.is_leaf() {
            return;
        }
        let k = self.kids.len();
        let ratios = self.ratios(weights);
        let total = (if self.across { r.w } else { r.h }) - gap * (k as i32 - 1);
        let mut sizes = Vec::with_capacity(k);
        let (mut acc, mut start) = (0.0, 0);
        for (i, ratio) in ratios.iter().enumerate() {
            acc += ratio;
            let end = if i == k - 1 {
                total
            } else {
                (total as f64 * acc).round() as i32
            };
            sizes.push(end - start);
            start = end;
        }
        if respect_min {
            let mins: Vec<i32> = self
                .kids
                .iter()
                .map(|kid| {
                    let (w, h) = kid.min_size(tiles, gap);
                    if self.across {
                        w
                    } else {
                        h
                    }
                })
                .collect();
            fit_mins(&mut sizes, &mins, total);
        }
        let mut off = 0;
        for (kid, size) in self.kids.iter_mut().zip(sizes) {
            let cell = if self.across {
                Rect::new(r.x + off, r.y, size, r.h)
            } else {
                Rect::new(r.x, r.y + off, r.w, size)
            };
            kid.assign(cell, gap, weights, tiles, respect_min);
            off += size + gap;
        }
    }

    /// (tile index, cell) for every window; stacked windows share a cell.
    /// (chỉ số cửa sổ, ô) của mọi cửa sổ; cửa sổ xếp chồng dùng chung một ô.
    pub fn cells(&self, out: &mut Vec<(usize, Rect)>) {
        for &i in &self.leaf {
            out.push((i, self.rect));
        }
        for kid in &self.kids {
            kid.cells(out);
        }
    }

    /// One entry per cell, with the windows inside. / Mỗi ô một mục, kèm các cửa sổ bên trong.
    pub fn leaves(&self, out: &mut Vec<(Vec<usize>, Rect)>) {
        if self.is_leaf() {
            out.push((self.leaf.clone(), self.rect));
        }
        for kid in &self.kids {
            kid.leaves(out);
        }
    }

    pub fn keys(&self, out: &mut Vec<String>) {
        if !self.is_leaf() {
            out.push(self.key.clone());
            for kid in &self.kids {
                kid.keys(out);
            }
        }
    }

    fn path_to(&self, tile: usize, path: &mut Vec<usize>) -> bool {
        if self.is_leaf() {
            return self.leaf.contains(&tile);
        }
        for (i, kid) in self.kids.iter().enumerate() {
            path.push(i);
            if kid.path_to(tile, path) {
                return true;
            }
            path.pop();
        }
        false
    }

    /// The user dragged an edge of `tile` so that it now covers `frame`: find exactly the divider on
    /// that edge and move it; only the cell on the other side shrinks or grows. The new ratio is
    /// remembered. Returns false when no divider moved.
    /// Người dùng kéo một cạnh của `tile` để nó phủ `frame`: tìm đúng đường chia nằm ở cạnh đó rồi
    /// dịch theo; chỉ ô bên kia co lại hoặc giãn ra. Tỉ lệ mới được nhớ. Trả về false nếu không có
    /// đường chia nào dịch.
    pub fn learn_resize(&self, tile: usize, frame: Rect, weights: &mut Weights) -> bool {
        let mut path = Vec::new();
        if !self.path_to(tile, &mut path) {
            return false;
        }
        let mut leaf = self;
        for &i in &path {
            leaf = &leaf.kids[i];
        }
        let target = leaf.rect;
        let (mut node, mut any) = (self, false);
        for &i in &path {
            let child = &node.kids[i];
            let (k, across) = (node.kids.len(), node.across);
            let span = |r: &Rect| {
                if across {
                    (r.x, r.right())
                } else {
                    (r.y, r.bottom())
                }
            };
            let ((cs, ce), (ts, te), (fs, fe)) = (span(&child.rect), span(&target), span(&frame));
            let mut px: Vec<f64> = node
                .kids
                .iter()
                .map(|c| (if across { c.rect.w } else { c.rect.h }) as f64)
                .collect();
            let total: f64 = px.iter().sum();
            let mut hit = false;
            if i < k - 1 && (te - ce).abs() <= 2 && (fe - ce).abs() > 12 {
                shift(&mut px, i, (fe - ce) as f64, total);
                hit = true;
            }
            if i > 0 && (ts - cs).abs() <= 2 && (fs - cs).abs() > 12 {
                shift(&mut px, i - 1, (fs - cs) as f64, total);
                hit = true;
            }
            if hit && total > 0.0 {
                let ratios: Vec<f64> = px.iter().map(|x| x / total).collect();
                node.store(weights, &ratios);
                any = true;
            }
            node = child;
        }
        any
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Role;

    fn tiles(apps: &[&str]) -> Vec<Tile> {
        apps.iter()
            .enumerate()
            .map(|(i, a)| Tile::new(i as isize + 1, a, Role::Normal))
            .collect()
    }

    fn row(n: usize) -> Node {
        Node::split(true, "L:t", (0..n).map(|i| Node::leaf(vec![i])).collect())
    }

    #[test]
    fn soften_keeps_a_floor_and_sums_to_one() {
        let r = soften(&[10.0, 1.0]);
        assert!((r.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(r[1] >= 0.199, "{r:?}");
        assert_eq!(soften(&[0.0, 0.0]), vec![0.5, 0.5]);
    }

    #[test]
    fn fit_mins_moves_pixels_from_cells_with_slack() {
        let mut s = vec![300, 300, 300];
        fit_mins(&mut s, &[500, 0, 0], 900);
        assert_eq!(s.iter().sum::<i32>(), 900);
        assert_eq!(s[0], 500);
        assert!(s[1] > 0 && s[2] > 0);
        // Impossible: left untouched. / Không thể vừa: giữ nguyên.
        let mut s = vec![450, 450];
        fit_mins(&mut s, &[600, 600], 900);
        assert_eq!(s, vec![450, 450]);
        // Odd pixels. / Pixel lẻ.
        let mut s = vec![101, 100, 100];
        fit_mins(&mut s, &[104, 98, 98], 301);
        assert_eq!(s.iter().sum::<i32>(), 301);
        assert!(s[0] >= 104 && s[1] >= 98 && s[2] >= 98, "{s:?}");
    }

    #[test]
    fn cells_fill_the_area_with_even_gaps() {
        let ts = tiles(&["a.exe", "b.exe", "c.exe"]);
        let mut n = row(3);
        n.finish(&ts, 1.0, false);
        n.assign(Rect::new(10, 20, 1000, 600), 8, &Weights::new(), &ts, true);
        let mut cells = Vec::new();
        n.cells(&mut cells);
        assert_eq!(cells.len(), 3);
        assert_eq!(cells[0].1.x, 10);
        assert_eq!(cells[2].1.right(), 1010);
        for pair in cells.windows(2) {
            assert_eq!(pair[1].1.x - pair[0].1.right(), 8);
        }
        assert!(cells.iter().all(|c| c.1.y == 20 && c.1.h == 600));
    }

    #[test]
    fn learned_ratio_follows_the_app_when_cells_swap() {
        let mut w = Weights::new();
        let ts = tiles(&["code.exe", "chrome.exe"]);
        let mut n = row(2);
        n.finish(&ts, 1.0, true);
        n.store(&mut w, &[0.7, 0.3]);
        assert_eq!(n.ratios(&w), vec![0.7, 0.3]);
        // Same apps, swapped cells: code keeps its 70%. / Cùng ứng dụng, đổi ô: code vẫn giữ 70%.
        let ts = tiles(&["chrome.exe", "code.exe"]);
        let mut n = row(2);
        n.finish(&ts, 1.0, true);
        assert_eq!(n.ratios(&w), vec![0.3, 0.7]);
        // Other apps: not affected. / Ứng dụng khác: không ảnh hưởng.
        let ts = tiles(&["winword.exe", "excel.exe"]);
        let mut n = row(2);
        n.finish(&ts, 1.0, true);
        assert_eq!(n.ratios(&w), vec![0.5, 0.5]);
    }

    #[test]
    fn dragging_an_edge_moves_only_that_divider() {
        let ts = tiles(&["a.exe", "b.exe", "c.exe"]);
        let mut w = Weights::new();
        let area = Rect::new(0, 0, 1216, 600);
        let mut n = row(3);
        n.finish(&ts, 1.0, false);
        n.assign(area, 8, &w, &ts, true);
        let first = n.kids[0].rect;
        let third = n.kids[2].rect;
        // Right edge of the first window dragged 100 px to the right.
        // Cạnh phải của cửa sổ đầu được kéo sang phải 100 px.
        let frame = Rect::new(first.x, first.y, first.w + 100, first.h);
        assert!(n.learn_resize(0, frame, &mut w));
        n.assign(area, 8, &w, &ts, true);
        assert!((n.kids[0].rect.w - (first.w + 100)).abs() <= 1);
        assert!((n.kids[2].rect.w - third.w).abs() <= 1);
        assert!((n.kids[2].rect.x - third.x).abs() <= 1);
        // A window that only moved teaches nothing. / Cửa sổ chỉ bị dời thì không học gì.
        let before = w.clone();
        let middle = n.kids[1].rect;
        assert!(!n.learn_resize(1, middle, &mut w));
        assert_eq!(w, before);
        // Each cell keeps at least 10%. / Mỗi ô giữ tối thiểu 10%.
        let huge = Rect::new(first.x, first.y, 5000, first.h);
        n.learn_resize(0, huge, &mut w);
        n.assign(area, 8, &w, &ts, true);
        assert!(n.kids[1].rect.w >= 119, "{:?}", n.kids[1].rect);
    }

    #[test]
    fn minimum_sizes_are_respected() {
        let mut ts = tiles(&["a.exe", "b.exe", "c.exe"]);
        ts[2].min_w = 700;
        let mut n = row(3);
        n.finish(&ts, 1.0, false);
        n.assign(Rect::new(0, 0, 1216, 600), 8, &Weights::new(), &ts, true);
        assert!(n.kids[2].rect.w >= 700);
        assert_eq!(n.kids[2].rect.right(), 1216);
        assert_eq!(n.min_size(&ts, 8), (716, 0));
        n.assign(Rect::new(0, 0, 1216, 600), 8, &Weights::new(), &ts, false);
        assert!(n.kids[2].rect.w < 700);
    }
}
