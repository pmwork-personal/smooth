//! Where the islands go: side by side, a row in the middle of the screen and one at each end.

use crate::{rect, Rect};

/// Left, top, right and bottom, in pixels.
pub type Sides = [i32; 4];

/// Where a maximised window belongs once the room for windows is another one. It reaches beyond the room by its own border,
/// `most` at most and the same on every side. `None` for one that does not fill the old room, such as one that has followed
/// already.
pub fn follow_room(window: Sides, old: Sides, new: Sides, most: i32) -> Option<Sides> {
    let beyond = [old[0] - window[0], old[1] - window[1], window[2] - old[2], window[3] - old[3]];
    let (least, largest) = (*beyond.iter().min()?, *beyond.iter().max()?);
    (old != new && least >= 0 && largest <= most && largest - least <= 2).then(|| std::array::from_fn(|i| window[i] + new[i] - old[i]))
}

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

/// The three rows of a bar, from left to right: one at each end, and one in the middle of the screen, which steps aside
/// only when one of the others needs the room. When nothing helps they are one long row, and never lie on each other.
pub fn rows<K: Copy>(parts: [&[Item<K>]; 3], width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    // Each with the gap behind it.
    let [left, middle, right] = parts.map(|v| v.iter().map(|i| i.w + gap).sum::<f32>());
    let centred = |w: f32| ((width - w + gap) / 2.0).round();
    let (from, to) = (margin + left, (width - margin + gap - right).floor());
    let starts = if from + middle <= to {
        [margin, centred(middle).min(to - middle).max(from), to]
    } else {
        let x = centred(left + middle + right);
        [x, x + left, x + left + middle]
    };
    let mut out = Vec::with_capacity(parts.iter().map(|p| p.len()).sum());
    for (v, mut x) in parts.into_iter().zip(starts) {
        for i in v {
            out.push(Placed { kind: i.kind, x, w: i.w });
            x += i.w + gap;
        }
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
/// point of it stays where it was: 0 is the left edge, 1 the right one. It moves aside before anyone has to go.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let old = row[at];
    // Neighbours stay neighbours; what stands further away moves only if it has to.
    make_room(row, at, old.x + (old.w - w) * hold, w, width, (gap, margin), true)
}
/// One island of a row takes a different width, with its middle at `middle`. The others stay where they are, unless it needs
/// their place.
pub fn stand<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, middle: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    make_room(row, at, middle - w / 2.0, w, width, (gap, margin), false)
}
/// `along`: those right beside it go where it goes. As long as there is room for all of them anywhere, it goes where all of them fit. Only
/// then the outermost are left out, on the side that lacks more.
fn make_room<K: Copy>(row: &[Placed<K>], at: usize, x: f32, w: f32, width: f32, (gap, margin): (f32, f32), along: bool) -> Vec<Placed<K>> {
    let need = |v: &[Placed<K>]| v.iter().map(|p| p.w + gap).sum::<f32>();
    let (mut from, mut to) = (0, row.len());
    let (least, most) = loop {
        let (least, most) = (margin + need(&row[from..at]), width - margin - w - need(&row[at + 1..to]));
        if least <= most || from == at && to == at + 1 {
            break (least, most.max(least));
        }
        if to == at + 1 || from < at && least - x >= x - most {
            from += 1;
        } else {
            to -= 1;
        }
    };
    let (row, at) = (&row[from..to], at - from);
    // Not a hair less than they need, or the last one would not fit after all.
    let mut out = vec![Placed { x: x.round().min(most.floor()).max(least.ceil().min(most)), w, ..row[at] }];
    let touch = |a: &Placed<K>, b: &Placed<K>| along && b.x - a.x - a.w <= gap + 1.0;
    for k in (0..at).rev() {
        let (p, next) = (&row[k], out[0].x);
        let x = next - gap - p.w;
        let x = if touch(p, &row[k + 1]) { x } else { x.min(p.x) };
        out.insert(0, Placed { x, ..*p });
    }
    for k in at + 1..row.len() {
        let (p, last) = (&row[k], out[out.len() - 1]);
        let x = last.x + last.w + gap;
        let x = if touch(&row[k - 1], p) { x } else { x.max(p.x) };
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

/// `now` is a new order for some of `all`: they share the places they had, and those that are new come last.
pub fn reorder(all: &[String], now: &[String]) -> Vec<String> {
    let mut next = now.iter();
    let mut out: Vec<String> = all.iter().filter_map(|k| if now.contains(k) { next.next() } else { Some(k) }).cloned().collect();
    out.extend(next.cloned());
    out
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

/// How high the window that draws is to be, on a screen of `full`. `rest`: what the bar needs, or `None` while something is open
/// that can be anywhere. It grows at once, and shrinks only when nothing moves any more.
pub fn show_height(now: i32, rest: Option<i32>, full: i32, still: bool) -> i32 {
    let want = rest.map_or(full, |r| r.clamp(1, full.max(1)));
    if want > now || still {
        want
    } else {
        now
    }
}

/// How much of a screen's height is left above the keyboard on it, both as `left, top, right, bottom`.
/// A small keyboard that floats somewhere, or one on another screen, takes nothing.
pub fn above_keyboard(screen: (i32, i32, i32, i32), keyboard: (i32, i32, i32, i32)) -> i32 {
    let (left, top, right, bottom) = screen;
    let whole = bottom - top;
    let across = keyboard.2.min(right) - keyboard.0.max(left);
    let docked = keyboard.1 > top && keyboard.1 < bottom && keyboard.3 >= bottom - 8 && across * 2 > right - left;
    if docked {
        // On a very low screen there is no place for both.
        (keyboard.1 - top).max(whole / 3)
    } else {
        whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn a_docked_keyboard_takes_room_and_a_floating_one_does_not() {
        let screen = (0, 0, 2880, 1920);
        assert_eq!(above_keyboard(screen, (0, 1100, 2880, 1920)), 1100);
        assert_eq!(above_keyboard(screen, (1800, 1300, 2700, 1800)), 1920);
        assert_eq!(above_keyboard(screen, (0, 200, 2880, 1920)), 640);
        // Hidden below the edge, and on the screen next to it.
        assert_eq!(above_keyboard(screen, (0, 1920, 2880, 2700)), 1920);
        assert_eq!(above_keyboard(screen, (2880, 1100, 5760, 1920)), 1920);
        assert_eq!(above_keyboard((-1920, -200, 0, 880), (-1920, 500, 0, 880)), 700);
    }
    #[test]
    fn a_maximised_window_follows_the_room() {
        let (all, taskbar, bar) = ([0, 0, 2560, 1440], [0, 0, 2560, 1392], [0, 0, 2560, 1382]);
        assert_eq!(follow_room([-8, -8, 2568, 1400], taskbar, all, 20), Some([-8, -8, 2568, 1448]));
        assert_eq!(follow_room([-8, -8, 2568, 1448], all, bar, 20), Some([-8, -8, 2568, 1390]));
        assert_eq!(follow_room([0, 0, 2560, 1392], taskbar, bar, 20), Some(bar), "without a border");
        // To the other side of the screen, and on a screen to the left of the main one.
        assert_eq!(follow_room([-1928, 352, 8, 1390], [-1920, 360, 0, 1382], [-1920, 418, 0, 1440], 20), Some([-1928, 410, 8, 1448]));
        // It is there already, it is not that large, it was never the size of the room, or nothing has changed.
        assert_eq!(follow_room([-8, -8, 2568, 1400], bar, taskbar, 20), None);
        assert_eq!(follow_room([100, 100, 900, 700], taskbar, all, 20), None);
        assert_eq!(follow_room([-8, -8, 1288, 1400], taskbar, all, 20), None);
        assert_eq!(follow_room([-8, -8, 2568, 1400], taskbar, taskbar, 20), None);
    }
    #[test]
    fn who_is_away_keeps_the_place() {
        let s = |v: &str| v.chars().map(String::from).collect::<Vec<_>>();
        assert_eq!(reorder(&s("axbyc"), &s("cab")), s("cxayb"));
        assert_eq!(reorder(&s("ax"), &s("nam")), s("nxam"));
        assert_eq!(reorder(&[], &s("ab")), s("ab"));
    }
    #[test]
    fn the_drawing_window_is_no_larger_than_the_bar_at_rest() {
        assert_eq!(show_height(1080, Some(94), 1080, true), 94);
        // A panel opens: there is room before it is drawn. It closes: the room stays until it is gone.
        assert_eq!(show_height(94, None, 1080, false), 1080);
        assert_eq!(show_height(1080, Some(94), 1080, false), 1080);
        // A notification makes the pill taller.
        assert_eq!(show_height(94, Some(110), 1080, false), 110);
        assert_eq!(show_height(94, Some(2000), 1080, true), 1080);
    }
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    #[test]
    fn what_opens_on_the_spot_leaves_the_others_alone() {
        let r = row(&[it('p', 200.0), it('a', 600.0), it('i', 100.0)], 1920.0);
        let (a, end) = (r[1], r[1].x + r[1].w);
        let open = |w, middle| stand(&r, 'a', w, middle, 1920.0, 8.0, 8.0);
        for middle in [a.x + 60.0, a.x + 300.0, end - 60.0] {
            let v = open(94.0, middle);
            assert_eq!((v[1].x + 47.0, v[0], v[2]), (middle, r[0], r[2]));
        }
        // At the very end of the row, and with more in it than there is room for, it still is where it was asked to be.
        let v = open(94.0, a.x + 26.0);
        assert_eq!((v[1].x + 47.0, v[0].x + v[0].w + 8.0, v[2]), (a.x + 26.0, v[1].x, r[2]));
        let v = open(700.0, end - 26.0);
        assert_eq!((v[1].x + 350.0, v[2].x), (end - 26.0, v[1].x + 708.0));
        // But never off the screen, nor over anyone who has nowhere to go.
        assert_eq!(open(94.0, 3000.0).last().map(|p| (p.kind, p.x + p.w)), Some(('i', 1912.0)));
    }
    fn row(items: &[Item<char>], width: f32) -> Vec<Placed<char>> {
        rows([&[], items, &[]], width, 8.0, 8.0)
    }
    fn names(p: &[Placed<char>]) -> String {
        p.iter().map(|p| p.kind).collect()
    }
    #[test]
    fn the_middle_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            // Too narrow a screen loses the same on both sides.
            for w in [1920.0, 400.0] {
                let p = row(&items, w);
                let last = p.last().unwrap();
                assert!(even(&p) && p.len() == items.len(), "{p:?}");
                assert!((p[0].x - (w - last.x - last.w)).abs() <= 1.0, "{p:?}");
            }
        }
    }
    #[test]
    fn the_rows_at_the_ends_stay_there() {
        let (l, m, r) = ([it('d', 100.0)], [it('p', 200.0), it('a', 300.0)], [it('t', 60.0), it('s', 140.0)]);
        let p = rows([&l, &m, &r], 1920.4, 8.0, 8.0);
        assert_eq!((names(&p).as_str(), p[0].x, p[1].x, p[4].x + p[4].w), ("dpats", 8.0, 706.0, 1912.0));
        // Too little room for the middle to be in the middle: it goes as far aside as it has to.
        let p = rows([&l, &m, &r], 900.0, 8.0, 8.0);
        assert_eq!((p[0].x, p[1].x, p[3].x, p[2].x + p[2].w), (8.0, 168.0, 684.0, 676.0));
        for w in (300..2000).step_by(7) {
            for parts in [[&l[..], &m, &r], [&l, &m, &[]], [&[], &m, &r], [&m, &[], &l], [&[], &[], &m]] {
                let p = rows(parts, w as f32, 8.0, 8.0);
                assert!(p.windows(2).all(|w| w[1].x - w[0].x - w[0].w >= 8.0), "{p:?} on {w}");
                let all: f32 = p.iter().map(|p| p.w + 8.0).sum::<f32>() + 8.0;
                assert!(all > w as f32 || p[0].x >= 8.0 && p.iter().all(|p| p.x + p.w <= w as f32 - 8.0), "{p:?} on {w}");
            }
        }
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0);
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
    fn a_panel_moves_aside_before_anyone_has_to_go() {
        // Four at the left, two in the middle, one at the right, on a very wide screen.
        let r = [('c', 8.0, 240.0), ('g', 256.0, 240.0), ('d', 504.0, 130.0), ('n', 642.0, 150.0), ('p', 1240.0, 180.0), ('a', 1428.0, 470.0), ('s', 2580.0, 560.0)].map(|(kind, x, w)| Placed {
            kind,
            x,
            w,
        });
        let p = grow(&r, 'p', 1170.0, 0.5, 3148.0, 8.0, 8.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "cgdnpas");
        assert!(p[0].x == 8.0 && even(&p[..6]) && p[6] == r[6], "{p:?}");
        // With room for it, it stays in the middle.
        assert_eq!(grow(&r, 'p', 700.0, 0.5, 3148.0, 8.0, 8.0)[4].x, 980.0);
        // There is no room for all: one goes, and the rest is whole.
        let p = grow(&r, 'p', 1500.0, 0.5, 3148.0, 8.0, 8.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "gdnpas");
        assert!(p[0].x >= 8.0 && p[5].x + p[5].w <= 3140.0);
        assert!(p.windows(2).all(|w| w[1].x - w[0].x - w[0].w >= 8.0), "{p:?}");
        // Not even alone.
        assert_eq!(grow(&r, 'p', 4000.0, 0.5, 3148.0, 8.0, 8.0), [Placed { kind: 'p', x: 8.0, w: 4000.0 }]);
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
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(names(&p), "spa", "the outermost gives way");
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
