//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island, Zone};
use smooth_core::layout::{fit_apps, grow, row, slot, stand, Item, Placed};
use smooth_core::{rect, Rect};

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// On which side of a screen an island is.
pub fn zone_of(st: &State, monitor: isize, i: Island) -> Zone {
    match st.moving {
        Some((on, k, z)) if k == i && st.alike(on, monitor) => z,
        _ => st.cfg.bar.islands(st.display_key(monitor)).1.get(&i).copied().unwrap_or(i.home()),
    }
}
/// How long a row is, with a gap behind each.
fn length(row: impl Iterator<Item = f32>) -> f32 {
    row.map(|w| w + GAP).sum()
}
/// The zone nearest to an island of width `w` with its middle at `x`, and its place among those that are there already.
/// `others`: the other islands on the bar and their widths, from left to right. `now`: the place it has, if it is in that zone.
/// Between two zones it is halfway from where one would end to where the other would begin.
pub fn aim(st: &State, ctx: Ctx, others: &[(Island, f32)], x: f32, w: f32, now: impl Fn(Zone) -> Option<usize>) -> (Zone, usize) {
    let width = ctx.w;
    let of = |z: Zone| others.iter().filter(move |o| zone_of(st, ctx.monitor, o.0) == z).map(|o| o.1).collect::<Vec<f32>>();
    let (left, middle, right) = (of(Zone::Left), of(Zone::Middle), of(Zone::Right));
    let half = (length(middle.iter().copied()) + w) / 2.0;
    let one = (MARGIN + length(left.iter().copied()) + w + width / 2.0 - half) / 2.0;
    let two = (width - MARGIN - length(right.iter().copied()) - w + width / 2.0 + half) / 2.0;
    let (zone, rest) = if x < one {
        (Zone::Left, left)
    } else if x > two {
        (Zone::Right, right)
    } else {
        (Zone::Middle, middle)
    };
    let all = length(rest.iter().copied()) + w;
    let start = match zone {
        Zone::Left => MARGIN,
        Zone::Middle => (width - all) / 2.0,
        Zone::Right => width - MARGIN - all,
    };
    (zone, slot(&rest, now(zone).unwrap_or(rest.len() / 2), x - w / 2.0, w, start, GAP))
}
/// Three rows: one from the left end, one in the middle, one up to the right end. The middle gives way if it has to.
fn arrange(st: &State, monitor: isize, items: &[Item<Island>], width: f32) -> Vec<Placed<Island>> {
    let of = |z: Zone| row(&items.iter().filter(|i| zone_of(st, monitor, i.kind) == z).copied().collect::<Vec<_>>(), width, GAP);
    let shift = |mut v: Vec<Placed<Island>>, by: f32| {
        v.iter_mut().for_each(|p| p.x += by);
        v
    };
    let ends = |v: &[Placed<Island>]| v.first().zip(v.last()).map(|(a, b)| (a.x, b.x + b.w));
    let (left, middle, right) = (of(Zone::Left), of(Zone::Middle), of(Zone::Right));
    let by = ends(&left).map_or(0.0, |e| MARGIN - e.0);
    let left = shift(left, by);
    let by = ends(&right).map_or(0.0, |e| width - MARGIN - e.1);
    let right = shift(right, by);
    let (lo, hi) = (ends(&left).map_or(MARGIN, |e| e.1 + GAP), ends(&right).map_or(width - MARGIN, |e| e.0 - GAP));
    // Without any at the ends it is centred, whatever its width.
    let by = ends(&middle).filter(|_| left.len() + right.len() > 0).map_or(0.0, |(a, b)| a.min(hi - (b - a)).max(lo) - a);
    [left, shift(middle, by), right].concat()
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    islands_at(st, sh, ctx, grown, None)
}
/// `middle`: where the middle of the grown one is to be, whatever it was before. Then the others only move if they are in its way.
pub fn islands_at(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>, middle: Option<f32>) -> Vec<(Island, Rect)> {
    let order = st.order_on(ctx.monitor);
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // The apps take what the others leave.
    let row = st.row_on(ctx.monitor);
    let n = row.len();
    let lines = smooth_core::groups::lines(&row, &st.cfg.bar.app_folders).into_iter().filter(|l| *l).count() as f32 * bar::LINE;
    items.retain(|i| i.kind != Island::Apps || n > 0);
    // Not before there is something to say, and never without a card.
    items.retain(|i| i.kind != Island::Gpu || st.stats.gpu.is_some());
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (2.0 * bar::ENDS + bar::SLOT, ctx.w - MARGIN * 2.0 - others - lines);
        ctx.apps = fit_apps(n, bar::SLOT, 2.0 * bar::ENDS, room);
        if n == 0 && room >= 0.0 || n > 0 && ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = arrange(st, ctx.monitor, &items, ctx.w);
    if let (Some((i, s)), Some(x)) = (grown, middle) {
        placed = stand(&placed, i, s.0, x, ctx.w, GAP, MARGIN);
    } else if let Some((i, s)) = grown {
        // A panel stays over its island. One from the end of the bar opens towards the middle, one next to the pill away from it.
        let cx = |k: Island| placed.iter().find(|p| p.kind == k).map(|p| p.x + p.w / 2.0);
        let pill = cx(Island::Pill).filter(|_| zone_of(st, ctx.monitor, Island::Pill) == Zone::Middle).unwrap_or(ctx.w / 2.0);
        let hold = match zone_of(st, ctx.monitor, i) {
            Zone::Left => 0.0,
            Zone::Right => 1.0,
            Zone::Middle if i == Island::Pill => 0.5,
            Zone::Middle => (cx(i).unwrap_or(pill) < pill) as u8 as f32,
        };
        // Without its sides, what is left of Start stays where it is in the whole.
        let hold = match crate::views::hub::tucked(st, *ctx).filter(|_| i == Island::Pill && s == crate::views::hub::size(st, *ctx)) {
            Some((whole, left)) => {
                let find = |v: &[Placed<Island>]| v.iter().find(|p| p.kind == i).map(|p| (p.x, p.w));
                let at = find(&grow(&placed, i, whole, hold, ctx.w, GAP, MARGIN)).map(|p| p.0 + left);
                at.zip(find(&placed)).filter(|(_, old)| old.1 != s.0).map_or(hold, |(at, old)| (at - old.0) / (old.1 - s.0))
            }
            None => hold,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = bar::height(p.kind);
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => rest,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = MARGIN + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.tasks.push(smooth_core::tasks::Task { id: "app".into(), windows: vec![], pinned: true });
        st.stats.gpu = Some(Default::default());
        (Ctx { apps: 0, monitor: 0, w, h }, st)
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.tray_all = false;
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        let status = |v: &[(Island, Rect)]| v.iter().find(|x| x.0 == Island::Status).unwrap().1.w;
        assert_eq!(status(&shown) - status(&original), 32.0 + 11.0);
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Status).0 - status(&original);
        assert!(width > 42.0 && width <= ctx.w * 0.27);
    }
    #[test]
    fn the_wheel_changes_the_volume_only_by_the_music() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let turns = |st: &State, i, x| bar::turns_volume(st, &sh, ctx, i, x);
        let bare = bar::size(&st, &sh, ctx, Island::Status).0;
        assert!(turns(&st, Island::Status, 1.0) && turns(&st, Island::Status, bare - 1.0), "without icons on all of it");
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        st.tray.push(icon);
        let all = bar::size(&st, &sh, ctx, Island::Status).0;
        let icons = all - bare;
        assert!(icons > 32.0);
        assert!(!turns(&st, Island::Status, 1.0) && !turns(&st, Island::Status, icons - 1.0));
        assert!(turns(&st, Island::Status, icons + 1.0) && turns(&st, Island::Status, all - 1.0));
        // Nor on Start and the time, or anywhere else.
        assert!(!turns(&st, Island::Pill, 100.0) && !turns(&st, Island::Apps, 100.0));
    }

    #[test]
    fn pinned_tray_icons_put_the_others_away() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        for i in 0..5 {
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = format!("app:{i}");
            icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            icon.hidden = i == 1;
            st.tray.push(icon);
        }
        let wide = |st: &State| bar::size(st, &sh, ctx, Island::Status).0;
        assert_eq!(bar::tray_on_bar(&st, 0), (vec![0, 2, 3, 4], 0));
        let everything = wide(&st);
        st.cfg.bar.toggle_tray_pin("app:3");
        assert_eq!(bar::tray_on_bar(&st, 0), (vec![3], 3));
        // Three icons less, and an arrow.
        assert_eq!(everything - wide(&st), 3.0 * 32.0 - 33.0);
        // The bar stays as it is while one is held over the arrow. Let go of there, it is with the others.
        let held = |away: bool| crate::state::TrayDrag { monitor: 0, key: "app:3".into(), to_bar: !away, at: if away { usize::MAX } else { 0 }, away: true, columns: 8, rows: 1 };
        let before = wide(&st);
        st.tray_drag = Some(held(false));
        assert_eq!((bar::tray_on_bar(&st, 0), wide(&st)), ((vec![3], 3), before));
        st.tray_drag = Some(held(true));
        assert_eq!(bar::tray_rows(&st, 0), (vec![0, 2, 4, 3], vec![]));
        // With everything on the bar, the arrow comes as soon as one is picked up.
        st.tray_drag = Some(held(false));
        st.cfg.bar.toggle_tray_pin("app:3");
        assert_eq!(wide(&st) - everything, 33.0);
        st.cfg.bar.toggle_tray_pin("app:3");
        st.tray_drag = None;
        // What is pinned does not run: the arrow still leads to the others.
        st.tray[3].hidden = true;
        assert_eq!(bar::tray_on_bar(&st, 0), (vec![], 3));
        st.tray[3].hidden = false;
        st.cfg.bar.toggle_tray_pin("app:3");
        st.cfg.bar.tray_all = false;
        assert_eq!(bar::tray_on_bar(&st, 0), (vec![], 4));
        assert_eq!(islands(&st, &sh, &mut ctx, None).len(), st.cfg.bar.order.len());
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn start_moves_over_rather_than_hide_a_pill() {
        let sh = shared();
        let (mut ctx, mut st) = screen(3150.0, 1329.0);
        st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Cpu, Island::Gpu, Island::Disk, Island::Network, Island::Status];
        st.cfg.bar.zones = [(Island::Status, Zone::Right), (Island::Cpu, Zone::Left), (Island::Gpu, Zone::Left), (Island::Disk, Zone::Left), (Island::Network, Zone::Left)].into();
        st.tasks = (0..11).map(|i| smooth_core::tasks::Task { id: format!("app{i}"), windows: vec![], pinned: true }).collect();
        let before = islands(&st, &sh, &mut ctx, None);
        for w in [900.0, 1170.0, 1400.0] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 800.0))));
            assert_eq!(v.iter().map(|i| i.0).collect::<Vec<_>>(), before.iter().map(|i| i.0).collect::<Vec<_>>());
            assert!(v[0].1.x >= MARGIN && v.windows(2).all(|p| p[1].1.x >= p[0].1.right() + GAP - 0.01), "{v:?}");
        }
    }
    #[test]
    fn icons_hidden_on_one_screen_stay_on_the_other() {
        use crate::state::Display;
        let mut st = screen(1920.0, 1080.0).1;
        for i in 0..5 {
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = format!("app:{i}");
            icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            st.tray.push(icon);
        }
        st.main = 1;
        st.displays = [(1, "one"), (2, "two")].map(|(monitor, key)| Display { monitor, key: key.into(), size: (0, 0) }).to_vec();
        st.cfg.bar.tray_pins = ["app:0", "app:1", "app:2"].map(String::from).to_vec();
        assert_eq!(bar::tray_on_bar(&st, 2), bar::tray_on_bar(&st, 1));
        // While it is dragged away on the second, nothing moves on the first.
        st.tray_drag = Some(crate::state::TrayDrag { monitor: 2, key: "app:0".into(), to_bar: false, at: 0, away: false, columns: 3, rows: 1 });
        assert_eq!((bar::tray_rows(&st, 2), bar::tray_rows(&st, 1)), ((vec![0, 3, 4], vec![1, 2]), (vec![3, 4], vec![0, 1, 2])));
        st.tray_drag = None;
        let change = |st: &mut State, monitor, key: &'static str| {
            let f = st.tray_change(monitor, move |t| t.toggle(key));
            f(&mut st.cfg);
        };
        change(&mut st, 2, "app:0");
        assert_eq!((bar::tray_on_bar(&st, 1), bar::tray_on_bar(&st, 2)), ((vec![0, 1, 2], 2), (vec![1, 2], 3)));
        change(&mut st, 1, "app:2");
        assert_eq!((bar::tray_on_bar(&st, 1), bar::tray_on_bar(&st, 2)), ((vec![0, 1], 3), (vec![1, 2], 3)));
        // Also if the first change is on the main screen.
        st.cfg.bar.trays.clear();
        change(&mut st, 1, "app:4");
        assert_eq!((bar::tray_on_bar(&st, 1).0, bar::tray_on_bar(&st, 2).0), (vec![0, 1, 4], vec![0, 1]));
    }
    #[test]
    fn a_pill_can_be_elsewhere_on_another_screen() {
        use crate::state::Display;
        let sh = shared();
        let (wide, mut st) = screen(3150.0, 1329.0);
        // The second one stands on its side.
        let (mut one, mut two) = (Ctx { monitor: 1, ..wide }, Ctx { monitor: 2, w: 886.0, h: 1575.0, ..wide });
        st.main = 1;
        st.displays = [(1, "one"), (2, "two")].map(|(monitor, key)| Display { monitor, key: key.into(), size: (0, 0) }).to_vec();
        st.cfg.bar.arrange_islands(None, |b| b.put(Island::Status, Some(Zone::Right)));
        let find = |v: &[(Island, Rect)], i| v.iter().find(|x| x.0 == i).unwrap().1;
        let (first, second) = (islands(&st, &sh, &mut one, None), islands(&st, &sh, &mut two, None));
        assert!(st.alike(1, 2) && find(&second, Island::Pill).x > MARGIN);
        let key = st.display_key(2).map(str::to_string);
        assert_eq!((key.as_deref(), st.display_key(1)), (Some("two"), None));
        st.cfg.bar.arrange_islands(key.as_deref(), |b| b.put(Island::Pill, Some(Zone::Left)));
        let now = islands(&st, &sh, &mut two, None);
        assert_eq!(find(&now, Island::Pill).x, MARGIN);
        assert_eq!(find(&now, Island::Status).right(), 886.0 - MARGIN);
        assert_eq!(islands(&st, &sh, &mut one, None), first);
        // What is being dragged on one of them leaves the other alone.
        st.moving = Some((2, Island::Apps, Zone::Right));
        assert_eq!((zone_of(&st, 2, Island::Apps), zone_of(&st, 1, Island::Apps)), (Zone::Right, Zone::Middle));
        assert_eq!(islands(&st, &sh, &mut one, None), first);
    }
    #[test]
    fn what_runs_is_on_the_bar_and_folders_stay_folders_beside_it() {
        use smooth_core::tasks::Task;
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.tasks = (0..40).map(|i| Task { id: format!("app{i}"), windows: if i > 36 { vec![i] } else { vec![] }, pinned: true }).collect();
        smooth_core::groups::join(&mut st.cfg.bar.app_folders, "app31", "app30");
        let w = islands(&st, &sh, &mut ctx, None).iter().find(|i| i.0 == Island::Apps).unwrap().1.w;
        let row = st.split_on(ctx.monitor, ctx.apps);
        assert!(ctx.apps < 39 && row.bar.len() == ctx.apps && row.bar.len() + row.rest.len() == 39);
        assert_eq!(row.bar[ctx.apps - 3..].iter().map(|c| c.id()).collect::<Vec<_>>(), ["app37", "app38", "app39"]);
        assert!(row.rest.iter().any(|c| c.id() == "folder:1" && c.tasks().len() == 2));
        // Another one starts: it takes the place of one that does not run, and nothing gets wider.
        st.tasks[35].windows = vec![99];
        assert_eq!(islands(&st, &sh, &mut ctx, None).iter().find(|i| i.0 == Island::Apps).unwrap().1.w, w);
        let now = st.split_on(ctx.monitor, ctx.apps);
        assert!(now.bar.iter().any(|c| c.id() == "app35") && now.rest.first() == row.bar.get(ctx.apps - 4));
    }
    #[test]
    fn without_apps_there_is_no_island_for_them() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let v = islands(&st, &sh, &mut ctx, None);
        let at = |k| v.iter().find(|i| i.0 == k).map(|i| (i.1.y, i.1.h));
        assert_eq!(at(Island::Apps), at(Island::Pill), "they are level");
        let all = islands(&st, &sh, &mut ctx, None).len();
        st.tasks.clear();
        let v = islands(&st, &sh, &mut ctx, None);
        assert!(v.len() == all - 1 && v.iter().all(|i| i.0 != Island::Apps));
    }
    #[test]
    fn no_card_no_island() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        assert!(islands(&st, &sh, &mut ctx, None).iter().any(|i| i.0 == Island::Gpu));
        st.stats.gpu = None;
        assert!(islands(&st, &sh, &mut ctx, None).iter().all(|i| i.0 != Island::Gpu));
    }
    #[test]
    fn the_pill_counts_notifications() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let wide = |st: &State| bar::size(st, &sh, ctx, Island::Pill).0;
        let none = wide(&st);
        st.notes = (0..120).map(|id| smooth_platform::notify::Note { id, app: "a".into(), aumid: String::new(), title: "t".into(), body: String::new(), at: 0, face: None, link: None }).collect();
        let many = wide(&st);
        assert!(many > none && many < none + 40.0);
        st.cfg.home.notifications = false;
        assert!(wide(&st) < none);
    }
    #[test]
    fn music_folds_away_when_it_does_not_play() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let track = |playing| {
            let t = smooth_platform::media::Track {
                app: "p".into(),
                title: "A long title of a song that goes on and on".into(),
                artist: "Somebody".into(),
                cover: None,
                playing,
                position: 0.0,
                duration: 0.0,
                at: std::time::Instant::now(),
                can_next: false,
                can_prev: false,
                can_seek: false,
                sources: 1,
            };
            Some(t)
        };
        let wide = |st: &State| bar::size(st, &sh, ctx, Island::Status).0;
        let rest = wide(&st);
        let pill = bar::size(&st, &sh, ctx, Island::Pill).0;
        // It was never playing while we looked, so nobody has just paused it.
        st.plays(track(false));
        assert_eq!(wide(&st), rest);
        st.plays(track(true));
        assert!(wide(&st) > rest + 100.0);
        assert_eq!(bar::size(&st, &sh, ctx, Island::Pill).0, pill, "it is not in the pill");
        // On a screen that stands on its side there is less of it.
        let narrow = Ctx { w: 1310.0, ..ctx };
        assert!(wide(&st) - bar::size(&st, &sh, narrow, Island::Status).0 > 40.0);
        st.plays(track(false));
        assert!(st.music().is_some(), "for a moment it can be resumed");
        // Told about the same pause again: the time does not start over.
        let until = st.music_until;
        st.plays(track(false));
        assert!(st.music_until == until && until.is_some());
        st.music_until = Some(std::time::Instant::now());
        assert_eq!(wide(&st), rest);
        st.plays(track(true));
        assert!(st.music().is_some() && st.music_until.is_none());
        st.plays(None);
        assert_eq!(wide(&st), rest);
    }
    #[test]
    fn the_volume_is_next_to_the_music() {
        let sh = shared();
        for w in [1920.0, 1080.0] {
            let (ctx, mut st) = screen(w, 1080.0);
            let wide = |st: &State, i| bar::size(st, &sh, ctx, i).0;
            let (pill, music) = (wide(&st, Island::Pill), wide(&st, Island::Status));
            st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
            assert_eq!(wide(&st, Island::Pill), pill, "Start stays as it is");
            assert!(wide(&st, Island::Status) > music + 100.0 && st.speaks());
            // The pill leaves before it changes.
            st.volume_until = Some(std::time::Instant::now() + crate::state::LEAVES);
            assert!(wide(&st, Island::Status) > music + 100.0 && !st.speaks());
            st.volume_until = Some(std::time::Instant::now());
            assert_eq!(wide(&st, Island::Status), music);
        }
    }
    #[test]
    fn the_ends_of_the_apps_go_around_the_round_drop() {
        assert_eq!(smooth_compose::liquid::ROUND, bar::PILL_H);
        assert_eq!(bar::ENDS + bar::SLOT / 2.0, bar::PILL_H / 2.0);
    }
    #[test]
    fn three_zones() {
        let sh = shared();
        for (w, h) in [(5120.0, 2160.0), (1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            let (mut ctx, mut st) = screen(w, h);
            let find = |v: &[(Island, Rect)], i| v.iter().find(|x| x.0 == i).map(|x| x.1);
            let apart = |v: &[(Island, Rect)]| v.windows(2).all(|p| p[1].1.x >= p[0].1.right() + GAP - 1.0);
            st.cfg.bar.zones = [(Island::Status, Zone::Right), (Island::Cpu, Zone::Left), (Island::Gpu, Zone::Left)].into();
            let v = islands(&st, &sh, &mut ctx, None);
            assert_eq!(find(&v, Island::Status).unwrap().right(), w - MARGIN);
            assert!(v[0].1.x == MARGIN && apart(&v), "{v:?}");
            let open = islands(&st, &sh, &mut ctx, Some((Island::Status, (384.0, 500.0))));
            assert_eq!(find(&open, Island::Status).unwrap().right(), w - MARGIN);
            assert!(apart(&open), "{open:?}");
            if w >= 1920.0 {
                // The middle is the middle, whatever the ends are like, and far away nobody notices the panel.
                let mid: Vec<_> = v.iter().filter(|i| zone_of(&st, 0, i.0) == Zone::Middle).collect();
                assert!((mid[0].1.x - (w - mid[mid.len() - 1].1.right())).abs() <= 1.0);
                assert_eq!(find(&open, Island::Cpu), find(&v, Island::Cpu));
            }
        }
    }
    #[test]
    fn a_dragged_island_goes_to_the_nearest_zone() {
        let sh = shared();
        for (w, h) in [(5120.0, 2160.0), (1920.0, 1080.0)] {
            let (mut ctx, mut st) = screen(w, h);
            let start = islands(&st, &sh, &mut ctx, None);
            for (me, r) in &start {
                let others: Vec<_> = start.iter().filter(|x| x.0 != *me).map(|x| (x.0, x.1.w)).collect();
                let mut seen = vec![];
                let end = MARGIN + r.w / 2.0;
                for k in 0..=100 {
                    let x = end + (w - 2.0 * end) * k as f32 / 100.0;
                    let (zone, at) = aim(&st, ctx, &others, x, r.w, |_| None);
                    // Being there already makes no difference to the zone.
                    st.moving = Some((0, *me, zone));
                    assert_eq!(aim(&st, ctx, &others, x, r.w, |_| Some(at)), (zone, at), "{me:?} at {x}");
                    let v = islands(&st, &sh, &mut ctx, None);
                    assert_eq!(v.len(), start.len());
                    st.moving = None;
                    if seen.last() != Some(&zone) {
                        seen.push(zone);
                    }
                }
                assert_eq!(seen, [Zone::Left, Zone::Middle, Zone::Right], "{me:?} on {w}");
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Dragged to the middle, it is one of the row there.
        st.cfg.bar.zones = [(Island::ShowDesktop, Zone::Middle)].into();
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[v.len() - 1].0, v[v.len() - 2].1.right() + GAP), (Island::ShowDesktop, v[v.len() - 1].1.x));
        // It is still in the corner next to the others at that end.
        st.cfg.bar.zones = [(Island::Status, Zone::Right)].into();
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[v.len() - 1].0, v[v.len() - 1].1.right()), (Island::ShowDesktop, ctx.w - MARGIN));
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
