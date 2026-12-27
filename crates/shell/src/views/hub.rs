//! Start and Home as one panel, next to each other, and the phone if there is one.
use super::{home, phone, start};
use crate::state::*;
use crate::ui::*;
use smooth_core::{rect, Rect};

/// The line between two parts, and Start as wide as it is alone, or on a narrow screen as narrow as it may get.
const LINE: f32 = 1.0;
const LEAST: f32 = 400.0;
/// How wide the phone and Start are. `None`: there is no room for all this, or it is not wanted.
fn parts(st: &State, ctx: Ctx) -> Option<(f32, f32)> {
    let room = ctx.w - 24.0 - home::W - LINE;
    let start = start::W.min(room);
    if !st.cfg.bar.together || start < LEAST {
        return None;
    }
    let phone = st.cfg.bar.phone && st.phone.is_some() && room - start >= phone::W + LINE;
    Some((if phone { phone::W + LINE } else { 0.0 }, start))
}
pub fn fits(st: &State, ctx: Ctx) -> bool {
    parts(st, ctx).is_some()
}
/// As high as Home, whatever is searched for or opened. While something is searched for, only Start is left.
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let (phone, start) = parts(st, ctx).unwrap_or((0.0, start::W));
    let sides = if start::searching(st) { 0.0 } else { phone + LINE + home::W };
    (start + sides, home::size(st, ctx).1.max(560.0).min(ctx.h - 24.0))
}
/// While only Start is left of it: how wide it is as a whole, and where in that Start is. It stays in that place.
pub fn tucked(st: &State, ctx: Ctx) -> Option<(f32, f32)> {
    let (phone, start) = parts(st, ctx).filter(|_| start::searching(st))?;
    Some((phone + start + LINE + home::W, phone))
}
/// Where Start is in it.
pub fn start_part(st: &State, ctx: Ctx, r: Rect) -> Rect {
    let (phone, start) = parts(st, ctx).unwrap_or((0.0, r.w));
    rect(r.x + phone, r.y, start, r.h)
}
pub fn draw(ui: &mut Ui) {
    if start::searching(ui.st) {
        return start::draw(ui);
    }
    let a = ui.p.area();
    let (left, start) = parts(ui.st, ui.ctx).unwrap_or((0.0, start::W));
    let line = |ui: &Ui, x: f32| ui.p.fill(rect(x - LINE, 18.0, LINE, a.h - 36.0), 0.0, ui.c.line);
    if left > 0.0 {
        ui.part(rect(0.0, 0.0, left - LINE, a.h), false, phone::draw);
        line(ui, left);
    }
    ui.part(rect(left, 0.0, start, a.h), false, start::draw);
    line(ui, left + start + LINE);
    // This side stays as it is, whatever moves in Home.
    ui.out.blocks.push(Block { id: 9, r: rect(0.0, 0.0, left + start + LINE, a.h), look: 0, boxed: false });
    ui.part(rect(left + start + LINE, 0.0, home::W, a.h), true, home::draw);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_takes_what_room_there_is_and_keeps_its_size() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let on = |w| Ctx { apps: 0, monitor: 0, w, h: 1300.0 };
        // A wide screen, an upright one, and one where they stay apart.
        assert_eq!([3150.0, 886.0, 800.0].map(|w| parts(&st, on(w))), [Some((0.0, 640.0)), Some((0.0, 405.0)), None]);
        assert!(size(&st, on(886.0)).0 <= 886.0 - 24.0);
        let before = size(&st, on(3150.0));
        st.phone = Some(Default::default());
        assert_eq!(size(&st, on(3150.0)), (before.0 + phone::W + LINE, before.1));
        // The phone is the first to go.
        assert_eq!(parts(&st, on(1300.0)), Some((0.0, 640.0)));
        let tall = size(&st, on(3150.0));
        st.month = true;
        st.recent = vec![("a".into(), "b".into()); 6];
        assert_eq!((size(&st, on(3150.0)), tucked(&st, on(3150.0))), (tall, None));
        // Searching leaves only Start, as wide and as high as it was.
        st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new("a"));
        assert_eq!((size(&st, on(3150.0)), tucked(&st, on(3150.0))), ((640.0, tall.1), Some((tall.0, phone::W + LINE))));
        st.cfg.bar.together = false;
        assert!(!fits(&st, on(3150.0)));
    }
}
