//! The phone, next to Start: what Phone Link shows beside the Start of Windows.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::phone::Entry;
use smooth_core::{rect, Rect};

pub const W: f32 = 244.0;
const PAD: f32 = 16.0;
const LINK: f32 = 42.0;
const RECENT: f32 = 56.0;

fn picture(ui: &Ui, e: &Entry, r: Rect, round: f32) {
    if let Some(b) = e.image.and_then(|i| ui.st.phone.as_ref()?.1.get(i)?.as_ref()) {
        let k = (r.w / b.w as f32).min(r.h / b.h as f32);
        ui.p.image(b, r.center(b.w as f32 * k, b.h as f32 * k), round, 1.0);
    }
}
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some((phone, _)) = &st.phone else { return };
    let mut a = ui.p.area().inset(PAD, 18.0);
    let head = a.cut_top(62.0);
    if let Some(d) = &phone.device {
        ui.spot(head, &phone.name, 14.0, Act::Url(d.url.clone()));
        picture(ui, d, rect(head.x + 6.0, head.y + 3.0, 34.0, 56.0), 5.0);
    }
    let mut q = rect(head.x + 50.0, head.y + 8.0, head.w - 56.0, head.h);
    ui.text(&phone.name, q.cut_top(22.0), 14.0, 600, c.text);
    let mut q = q.cut_top(22.0);
    for s in phone.signs.iter().take(4) {
        picture(ui, s, q.cut_left(16.0).center(15.0, 15.0), 0.0);
        q.cut_left(7.0);
    }
    ui.text(&phone.battery, q, 12.0, 400, c.dim);
    a.cut_top(12.0);

    let n = phone.links.len().min(5);
    if n > 0 {
        let mut card = a.cut_top(n as f32 * LINK + 8.0);
        ui.card(card);
        card = card.inset(4.0, 4.0);
        for e in &phone.links[..n] {
            let mut r = card.cut_top(LINK);
            ui.spot(r, &e.title, 12.0, Act::Url(e.url.clone()));
            r.cut_left(12.0);
            picture(ui, e, r.cut_left(18.0).center(17.0, 17.0), 0.0);
            r.cut_left(12.0);
            ui.text(&e.title, r, 13.0, 400, c.text);
        }
        a.cut_top(14.0);
    }
    let foot = a.cut_bottom(40.0);
    a.cut_bottom(8.0);
    if !phone.recent.is_empty() {
        ui.text(&phone.heading, a.cut_top(28.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for e in phone.recent.iter().take((a.h / RECENT) as usize) {
            let mut r = a.cut_top(RECENT);
            ui.spot(r.inset(0.0, 1.0), &format!("{}: {}", e.title, e.text), 12.0, Act::Url(e.url.clone()));
            r.cut_left(8.0);
            picture(ui, e, r.cut_left(32.0).center(32.0, 32.0), 9.0);
            r.cut_left(10.0);
            r.cut_right(6.0);
            ui.text(&e.title, rect(r.x, r.y + 9.0, r.w, 19.0), 13.0, 600, c.text);
            ui.text(&e.text, rect(r.x, r.y + 28.0, r.w, 18.0), 12.0, 400, c.dim);
        }
    }
    ui.button(foot.center(foot.w, 34.0), None, tr("Phone Link"), Kind::Quiet, Act::Url("ms-phone:".into()));
}
