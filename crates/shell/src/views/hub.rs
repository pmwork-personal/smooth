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
/// As high as Home, whatever is searched for or opened.
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let (phone, start) = parts(st, ctx).unwrap_or((0.0, start::W));
    (phone + start + LINE + home::W, home::size(st, ctx).1.max(560.0).min(ctx.h - 24.0))
}
/// Where Start is in it.
pub fn start_part(st: &State, ctx: Ctx, r: Rect) -> Rect {
    let (phone, start) = parts(st, ctx).unwrap_or((0.0, r.w));
    rect(r.x + phone, r.y, start, r.h)
}
pub fn draw(ui: &mut Ui) {
    let a = ui.p.area();
    let (left, start) = parts(ui.st, ui.ctx).unwrap_or((0.0, start::W));
    let line = |ui: &Ui, x: f32| ui.p.fill(rect(x - LINE, 18.0, LINE, a.h - 36.0), 0.0, ui.c.line);
    if left > 0.0 {
        ui.part(rect(0.0, 0.0, left - LINE, a.h), false, phone::draw);
        line(ui, left);
    }
    ui.part(rect(left, 0.0, start, a.h), false, start::draw);
    line(ui, left + start + LINE);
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
        st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new("a"));
        assert_eq!(size(&st, on(3150.0)), tall);
        st.cfg.bar.together = false;
        assert!(!fits(&st, on(3150.0)));
    }
}
