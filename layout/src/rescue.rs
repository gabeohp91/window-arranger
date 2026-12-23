//! Bringing back a window that is too big, too small or lost outside the screens: where to put it.
//! Pure geometry; the app does the moving.
//! Đưa về một cửa sổ quá to, quá nhỏ hoặc lạc ra ngoài màn hình: đặt nó ở đâu. Chỉ là hình học;
//! việc di chuyển do ứng dụng làm.

use crate::{Plan, Rect};

/// Smallest size given to a window brought back, in logical pixels.
/// Cỡ nhỏ nhất cho cửa sổ được đưa về, theo điểm ảnh lô-gic.
pub const FLOOR: (i32, i32) = (480, 320);

/// A window narrower or lower than this is too small to use comfortably, in logical pixels.
/// Cửa sổ hẹp hoặc thấp hơn mức này là quá nhỏ để dùng, theo điểm ảnh lô-gic.
pub const SMALL: (i32, i32) = (640, 400);

/// Largest part of the work area's width or height a handy window takes, so its edges stay clear.
/// Phần lớn nhất của bề ngang hay bề cao vùng làm việc mà cửa sổ vừa cỡ chiếm, để còn chừa mép.
const EDGE: f64 = 0.95;

fn overlap(a: &Rect, b: &Rect) -> i64 {
    let w = (a.right().min(b.right()) - a.x.max(b.x)).max(0) as i64;
    let h = (a.bottom().min(b.bottom()) - a.y.max(b.y)).max(0) as i64;
    w * h
}

/// Screen a window belongs to: the one holding its centre, else the one it covers most, else none.
/// Màn hình của một cửa sổ: màn hình chứa tâm của nó, không thì màn hình nó phủ nhiều nhất, không thì không có.
pub fn screen_of(frame: &Rect, screens: &[Rect]) -> Option<usize> {
    let (cx, cy) = frame.center();
    if let Some(i) = screens
        .iter()
        .position(|s| s.contains(cx.round() as i32, cy.round() as i32))
    {
        return Some(i);
    }
    screens
        .iter()
        .enumerate()
        .map(|(i, s)| (i, overlap(frame, s)))
        .filter(|(_, a)| *a > 0)
        .max_by_key(|(_, a)| *a)
        .map(|(i, _)| i)
}

/// Less than a short stretch of the title bar is on a screen: the window cannot be dragged back.
/// `title_h` = height of the title bar in real pixels.
/// Không đủ một đoạn thanh tiêu đề nằm trên màn hình: không kéo cửa sổ về được bằng chuột.
/// `title_h` = chiều cao thanh tiêu đề theo điểm ảnh thật.
pub fn unreachable(frame: &Rect, works: &[Rect], title_h: i32) -> bool {
    if frame.w <= 0 || frame.h <= 0 || works.is_empty() {
        return false;
    }
    let bar = Rect::new(frame.x, frame.y, frame.w, title_h.max(8));
    let grab = works
        .iter()
        .map(|w| overlap(&bar, w) / bar.h.max(1) as i64)
        .max()
        .unwrap_or(0);
    grab < 120.min(frame.w as i64)
}

/// The title bar cannot be grabbed, or most of the window is off every screen.
/// `title_h` = height of the title bar in real pixels.
/// Không nắm được thanh tiêu đề, hoặc phần lớn cửa sổ nằm ngoài mọi màn hình.
/// `title_h` = chiều cao thanh tiêu đề theo điểm ảnh thật.
pub fn lost(frame: &Rect, works: &[Rect], title_h: i32) -> bool {
    if frame.w <= 0 || frame.h <= 0 || works.is_empty() {
        return false;
    }
    if unreachable(frame, works, title_h) {
        return true;
    }
    let seen: i64 = works.iter().map(|w| overlap(frame, w)).sum();
    seen * 2 < frame.w as i64 * frame.h as i64
}

/// Bigger than the work area of its screen, but not covering the whole monitor like a full-screen
/// game or video does.
/// To hơn vùng làm việc của màn hình, nhưng không phủ trọn màn hình như trò chơi, video toàn màn hình.
pub fn oversized(frame: &Rect, work: &Rect, monitor: &Rect) -> bool {
    if frame.near(monitor, 2) {
        return false;
    }
    frame.w > work.w + 8 || frame.h > work.h + 8
}

/// Where to put a window brought back: `share` of the work area (e.g. 0.2 = one fifth), roughly
/// the window's own proportions, never under `min` (real pixels) nor over the work area, centred.
/// A window that cannot be resized keeps its size; when it is bigger than the work area its top
/// left corner goes to the top left of the work area so the title bar can be reached.
/// Chỗ đặt cửa sổ được đưa về: chiếm `share` vùng làm việc (vd 0,2 = một phần năm), giữ gần đúng tỉ
/// lệ riêng của cửa sổ, không nhỏ hơn `min` (điểm ảnh thật), không lớn hơn vùng làm việc, đặt giữa.
/// Cửa sổ không đổi cỡ được thì giữ cỡ; nếu nó to hơn vùng làm việc thì góc trên trái đặt vào góc
/// trên trái vùng làm việc để còn nắm được thanh tiêu đề.
pub fn centered(frame: &Rect, work: &Rect, share: f64, min: (i32, i32), resizable: bool) -> Rect {
    let (ww, wh) = (work.w.max(1), work.h.max(1));
    let (w, h) = if resizable {
        let area = ww as f64 * wh as f64 * share.clamp(0.05, 1.0);
        let own = frame.w as f64 / frame.h.max(1) as f64;
        let screen = ww as f64 / wh as f64;
        // Odd proportions (a sliver, a tower) are not worth keeping. / Tỉ lệ lạ (dải mỏng, cột cao) thì bỏ.
        let ratio = if frame.w > 0 && frame.h > 0 && (0.5..=2.6).contains(&own) {
            own
        } else {
            screen
        };
        let w = (area * ratio).sqrt();
        let h = w / ratio;
        (
            (w.round() as i32).max(min.0).min(ww),
            (h.round() as i32).max(min.1).min(wh),
        )
    } else {
        (frame.w.max(1), frame.h.max(1))
    };
    let x = if w >= ww { work.x } else { work.x + (ww - w) / 2 };
    let y = if h >= wh { work.y } else { work.y + (wh - h) / 2 };
    Rect::new(x, y, w, h)
}

/// The window already has a handy size: not over `share` of the work area, clear of its edges, and
/// not under `small` (real pixels).
/// Cửa sổ đang có cỡ vừa: không quá `share` vùng làm việc, chưa chạm mép, và không nhỏ hơn `small`
/// (điểm ảnh thật).
pub fn comfortable(frame: &Rect, work: &Rect, share: f64, small: (i32, i32)) -> bool {
    let area = |r: &Rect| r.w as f64 * r.h as f64;
    frame.w >= small.0.min(work.w / 2)
        && frame.h >= small.1.min(work.h / 2)
        && frame.w as f64 <= work.w as f64 * EDGE
        && frame.h as f64 <= work.h as f64 * EDGE
        && area(frame) <= area(work) * share * 1.02
}

/// Where a window the user can resize goes when brought back: a handy size is kept, a small one grows to
/// `share` of the work area, a big one shrinks (it never grows in either direction).
/// Chỗ của cửa sổ đổi cỡ được khi đưa về: cỡ đang vừa thì giữ, quá nhỏ thì nới ra `share` vùng làm việc,
/// quá to thì thu lại (không bao giờ nới thêm chiều nào).
pub fn back(frame: &Rect, work: &Rect, share: f64, min: (i32, i32), small: (i32, i32)) -> Rect {
    if comfortable(frame, work, share, small) {
        return centered(frame, work, share, min, false);
    }
    let r = centered(frame, work, share, min, true);
    let edge = |n: i32| (n as f64 * EDGE) as i32;
    let (mut w, mut h) = (r.w.min(edge(work.w)), r.h.min(edge(work.h)));
    if frame.w >= small.0 && frame.h >= small.1 {
        (w, h) = (w.min(frame.w), h.min(frame.h));
    }
    centered(&Rect::new(0, 0, w, h), work, share, min, false)
}

/// Windows that share a cell with another in a plan (the stacked ones).
/// Số cửa sổ phải dùng chung ô với cửa sổ khác trong một phương án (bị xếp chồng).
pub fn stacked(plan: &Plan) -> usize {
    let mut seen: Vec<Rect> = Vec::new();
    for (_, r) in &plan.cells {
        if !seen.contains(r) {
            seen.push(*r);
        }
    }
    plan.cells.len() - seen.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect::new(0, 0, 3840, 2088);
    const MON: Rect = Rect::new(0, 0, 3840, 2160);
    const SIDE: Rect = Rect::new(908, 2160, 1920, 1032);

    fn mid(r: &Rect, of: &Rect) -> bool {
        let (a, b) = (r.center(), of.center());
        (a.0 - b.0).abs() <= 1.0 && (a.1 - b.1).abs() <= 1.0
    }

    #[test]
    fn a_fifth_of_the_screen_in_the_middle() {
        // A window far bigger than the screen. / Cửa sổ to hơn màn hình nhiều.
        let huge = Rect::new(-300, -500, 5200, 3100);
        let r = centered(&huge, &WORK, 0.2, (720, 480), true);
        let share = (r.w as f64 * r.h as f64) / (WORK.w as f64 * WORK.h as f64);
        assert!((share - 0.2).abs() < 0.01, "{r:?} {share}");
        assert!(((r.w as f64 / r.h as f64) - 5200.0 / 3100.0).abs() < 0.01);
        assert!(mid(&r, &WORK));
        // Three quarters of the area (the default). / Ba phần tư diện tích (mặc định).
        let r = centered(&huge, &WORK, 0.75, (720, 480), true);
        let share = (r.w as f64 * r.h as f64) / (WORK.w as f64 * WORK.h as f64);
        assert!((share - 0.75).abs() < 0.01, "{r:?} {share}");
        assert!(mid(&r, &WORK));
        // A tiny window grows to the same share. / Cửa sổ tí hon được nới ra đúng phần đó.
        let tiny = Rect::new(100, 100, 220, 140);
        let r = centered(&tiny, &WORK, 0.2, (720, 480), true);
        assert!(r.w > 1500 && r.h > 900, "{r:?}");
        // A sliver takes the screen's proportions. / Dải mỏng lấy tỉ lệ của màn hình.
        let sliver = Rect::new(0, 0, 3000, 200);
        let r = centered(&sliver, &WORK, 0.25, (0, 0), true);
        assert!(((r.w as f64 / r.h as f64) - 3840.0 / 2088.0).abs() < 0.01, "{r:?}");
    }

    #[test]
    fn minimum_and_fixed_sizes_are_kept() {
        let r = centered(&Rect::new(0, 0, 800, 600), &WORK, 0.05, (1600, 1400), true);
        assert_eq!((r.w, r.h), (1600, 1400));
        // Never over the work area. / Không bao giờ vượt vùng làm việc.
        let r = centered(&Rect::new(0, 0, 800, 600), &SIDE, 0.2, (2500, 1500), true);
        assert_eq!((r.x, r.y, r.w, r.h), (SIDE.x, SIDE.y, SIDE.w, SIDE.h));
        // Fixed size: centred as it is. / Cỡ cố định: giữ nguyên rồi đặt giữa.
        let r = centered(&Rect::new(5000, 40, 900, 700), &SIDE, 0.2, (0, 0), false);
        assert_eq!((r.w, r.h), (900, 700));
        assert!(mid(&r, &SIDE));
        // Fixed and too tall: the title bar stays on screen. / Cố định mà quá cao: thanh tiêu đề vẫn trên màn hình.
        let r = centered(&Rect::new(0, -900, 1200, 1400), &SIDE, 0.2, (0, 0), false);
        assert_eq!(r.y, SIDE.y);
    }

    #[test]
    fn a_handy_size_is_kept() {
        let small = (960, 600);
        assert!(comfortable(&Rect::new(-500, 0, 1600, 1000), &WORK, 0.75, small));
        // Too small, too big, touching the edges. / Quá nhỏ, quá to, chạm mép.
        assert!(!comfortable(&Rect::new(0, 0, 300, 200), &WORK, 0.75, small));
        assert!(!comfortable(&Rect::new(0, 0, 3700, 2000), &WORK, 0.75, small));
        assert!(!comfortable(&Rect::new(0, 0, 1000, 2080), &WORK, 0.75, small));
        // Over the size the user picked. / To hơn mức người dùng chọn.
        assert!(!comfortable(&Rect::new(0, 0, 2600, 1400), &WORK, 0.25, small));
        // What bringing back gives is itself a handy size. / Cỡ sau khi đưa về cũng là cỡ vừa.
        for share in [0.25, 0.44, 0.6, 0.75] {
            let r = centered(&Rect::default(), &WORK, share, small, true);
            assert!(comfortable(&r, &WORK, share, small), "{share} {r:?}");
        }
    }

    #[test]
    fn bringing_back_never_enlarges_a_big_window() {
        let small = (640, 400);
        // Tall cell of the side screen: only the height shrinks. / Ô cao của màn hình phụ: chỉ thu chiều cao.
        let r = back(&Rect::new(916, 2168, 948, 1016), &SIDE, 0.75, (480, 320), small);
        assert_eq!((r.w, r.h), (948, 980));
        assert!(mid(&r, &SIDE));
        // Wide cell: only the width. / Ô rộng: chỉ thu chiều ngang.
        let r = back(&Rect::new(916, 2168, 1904, 504), &SIDE, 0.75, (480, 320), small);
        assert!(r.w < 1800 && r.h == 504, "{r:?}");
        // Too small grows, too big shrinks, all handy afterwards. / Quá nhỏ thì nới, quá to thì thu, sau đó đều vừa.
        for f in [(200, 150), (948, 1016), (1904, 504), (1904, 1016), (5200, 3100), (600, 1000)] {
            let r = back(&Rect::new(0, 0, f.0, f.1), &SIDE, 0.75, (480, 320), small);
            assert!(comfortable(&r, &SIDE, 0.75, small), "{f:?} {r:?}");
        }
    }

    #[test]
    fn reachable_title_bar() {
        let works = [WORK, SIDE];
        // Half hidden below, but the title bar can be grabbed. / Khuất quá nửa nhưng còn nắm được thanh tiêu đề.
        let low = Rect::new(1200, 3130, 900, 600);
        assert!(lost(&low, &works, 32) && !unreachable(&low, &works, 32));
        assert!(unreachable(&Rect::new(100, -200, 1600, 1000), &works, 45));
        assert!(!unreachable(&Rect::default(), &works, 45));
    }

    #[test]
    fn lost_and_oversized_windows_are_seen() {
        let works = [WORK, SIDE];
        let title = 45;
        assert!(!lost(&Rect::new(100, 100, 1600, 1000), &works, title));
        // Title bar above the top edge. / Thanh tiêu đề vượt mép trên.
        assert!(lost(&Rect::new(100, -200, 1600, 1000), &works, title));
        // Left on a monitor that was unplugged. / Bỏ lại trên màn hình đã rút.
        assert!(lost(&Rect::new(-2000, 300, 1600, 1000), &works, title));
        // Most of it below the bottom of the side screen. / Phần lớn rơi xuống dưới màn hình phụ.
        assert!(lost(&Rect::new(1000, 2900, 1200, 1000), &works, title));
        // Across two screens is fine. / Vắt qua hai màn hình thì không sao.
        assert!(!lost(&Rect::new(1200, 1700, 1200, 800), &works, title));
        assert!(oversized(&Rect::new(-8, -8, 3856, 2300), &WORK, &MON));
        assert!(!oversized(&MON, &WORK, &MON));
        assert!(!oversized(&Rect::new(0, 0, 3840, 2088), &WORK, &MON));
    }

    #[test]
    fn the_screen_of_a_window() {
        let works = [WORK, SIDE];
        assert_eq!(screen_of(&Rect::new(1000, 2300, 800, 600), &works), Some(1));
        assert_eq!(screen_of(&Rect::new(-1000, 100, 1200, 600), &works), Some(0));
        assert_eq!(screen_of(&Rect::new(-5000, 100, 1200, 600), &works), None);
    }
}
