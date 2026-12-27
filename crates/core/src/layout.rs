//! Where the islands go: side by side, the whole row in the middle of the screen.

use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = ((width - total) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// Where a dragged thing of width `w`, with its left edge at `x`, belongs in a row that begins at `start` with it in there.
/// `others`: the widths of the rest; `from`: the place it has now. It passes a neighbour once its own edge reaches the middle
/// of that one, so a wide thing can get past a narrow one at the very end.
pub fn slot(others: &[f32], from: usize, x: f32, w: f32, start: f32, gap: f32) -> usize {
    let mut at = from.min(others.len());
    let middle = |k: usize, at: usize| start + others[..k].iter().map(|o| o + gap).sum::<f32>() + if k >= at { w + gap } else { 0.0 } + others[k] / 2.0;
    while at < others.len() && x + w > middle(at, at) {
        at += 1;
    }
    while at > 0 && x < middle(at - 1, at) {
        at -= 1;
    }
    at
}

/// One island of a row takes a different width and the others make room for it. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    // Neighbours stay neighbours; what stands further away moves only if it has to.
    let touch = |a: &Placed<K>, b: &Placed<K>| b.x - a.x - a.w <= gap + 1.0;
    for k in (0..at).rev() {
        let (p, next) = (&row[k], out[0].x);
        let x = next - gap - p.w;
        let x = if touch(p, &row[k + 1]) { x } else { x.min(p.x) };
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    for k in at + 1..row.len() {
        let (p, last) = (&row[k], out[out.len() - 1]);
        let x = last.x + last.w + gap;
        let x = if touch(&row[k - 1], p) { x } else { x.max(p.x) };
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
    }
    out
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

/// What a dragged app would do where it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// Take that place; its own if nothing is near.
    Place(usize),
    /// Lie on that one.
    On(usize),
}
/// The same for things that can be put on one another. A neighbour is lain on around its middle, and gives way once the pointer is past it.
pub fn over(centres: &[f32], from: usize, x: f32, slot: f32) -> Over {
    let near = slot * 0.36;
    if let Some(i) = (0..centres.len()).find(|i| *i != from && (x - centres[*i]).abs() <= near) {
        return Over::On(i);
    }
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] + near {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] - near {
        i -= 1;
    }
    Over::Place(i)
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

/// Tight bounding box `(x, y, w, h)` covering `boxes`, clamped to `0..w` and `0..h`.
/// Empty input yields `(0, 0, 1, 1)` so an input window stays tiny and never spans the screen.
pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.clamp(0, mw), t.clamp(0, mh), r.clamp(0, mw), b.clamp(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    #[test]
    fn onto_a_neighbour_or_past_it() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!([20.0, 40.0, 55.0, 70.0, 80.0].map(|x| over(&c, 0, x, 40.0)), [Over::Place(0), Over::Place(0), Over::On(1), Over::On(1), Over::Place(1)]);
        // Having taken a place, it does not lie on the one that made room.
        assert_eq!(over(&c, 1, 78.0, 40.0), Over::Place(1));
        assert_eq!([500.0, -9.0].map(|x| over(&c, 2, x, 40.0)), [Over::Place(3), Over::Place(0)]);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0, 8.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn what_stands_apart_is_left_alone_by_a_panel() {
        let r = [('l', 8.0, 100.0), ('p', 500.0, 200.0), ('a', 708.0, 100.0), ('r', 1092.0, 100.0)].map(|(kind, x, w)| Placed { kind, x, w });
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert_eq!(p.iter().map(|p| p.x).collect::<Vec<_>>(), [8.0, 400.0, 808.0, 1092.0]);
        // In a corner a panel opens towards the middle.
        assert_eq!(grow(&r, 'l', 400.0, 0.0, 1200.0, 8.0, 8.0)[0], Placed { kind: 'l', x: 8.0, w: 400.0 });
    }
    #[test]
    fn a_dragged_island_finds_its_slot() {
        // 100 and 40 wide, from 8 on, and one of 200 on its way.
        let go = |from, x| slot(&[100.0, 40.0], from, x, 200.0, 8.0, 8.0);
        assert_eq!([go(0, 8.0), go(2, 8.0), go(1, 8.0)], [0, 0, 0], "the end can be reached");
        assert_eq!([go(0, 164.0), go(1, 164.0), go(2, 164.0)], [2, 2, 2]);
        assert_eq!(go(9, 5000.0), 2);
        assert_eq!(slot(&[], 3, 50.0, 10.0, 8.0, 8.0), 0);
        // Where it is let go it stays: asking again gives the same answer.
        for from in 0..3 {
            for x in -20..400 {
                let at = go(from, x as f32);
                assert_eq!(go(at, x as f32), at, "{from} {x}");
            }
        }
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
}
