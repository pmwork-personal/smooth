//! The mouse and the keyboard.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::overlay::{Cargo, Panel, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke};
use crate::ui::Role;
use crate::uia::Ask;
use crate::views::topic;
use crate::win::{self, Button, Ev};
use smooth_core::config::{Bar, Island, Zone};
use smooth_core::edit::{Move, TextBox};
use smooth_core::groups;
use smooth_core::groups::Cell;
use smooth_core::i18n::tr;
use smooth_core::layout::{drop_index, move_item};
use smooth_core::start::{self, Drop};
use smooth_core::{rect, Rect};
use smooth_platform::{audio, clipboard, keys, taskbar, util, wins};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What the held mouse button is doing. Screens are given by their input window.
pub enum Grab {
    None,
    /// Pressed on a place; it counts when released on the same one.
    Press {
        win: isize,
        slot: Slot,
        place: Place,
        label: String,
        button: Button,
        x: f32,
        y: f32,
        drag: Option<String>,
        take: Option<u64>,
    },
    /// The slider and its box, and whether it is one of the thick ones.
    Slide(Slide, Rect, bool),
    Text(Field, Slot),
    /// An app being moved along the bar.
    App(String, isize),
    /// One of those there is no room for on the bar, on its way to another place among them, onto another one, or to the bar.
    Spare(String, isize),
    /// An island, and how far from its middle it is held.
    Island(Island, f32),
    /// A notification icon on its way to or from the bar.
    Tray(String, isize),
    /// Something pinned in Start on its way to another place there.
    Pin(String, Slot),
    /// A window hanging on the pointer by its picture.
    Window,
}

/// Pointer travel that turns a click into a drag.
const APP_DRAG: f32 = 5.0;
const ISLAND_DRAG: f32 = 9.0;
/// How far past the end of the apps one of them has to be pulled to take them all along.
const PULL_OUT: f32 = 48.0;
const TAKE_DRAG: f32 = 6.0;
/// A click on a preview may be a hurried one.
const WINDOW_DRAG: f32 = 14.0;
/// How far one notch of the wheel scrolls.
const NOTCH: f32 = 92.0;

impl App {
    /// Is a folder of Start open on this screen?
    fn folded(&self, n: usize) -> bool {
        self.screens[n].surface(Slot::Fold).is_some()
    }
    fn index(&self, win: isize) -> Option<usize> {
        self.screens.iter().position(|s| s.input == win)
    }

    pub fn input(&mut self, e: Ev) {
        match e {
            Ev::Move(h, x, y) => self.moved(h, x, y),
            Ev::Leave(h) => {
                // Automatic checks only pretend to have a pointer, so Windows says it is not here.
                if matches!(self.grab, Grab::None) && !self.run.hands_off {
                    if let Some(n) = self.index(h) {
                        self.point(n, None);
                    }
                }
            }
            Ev::Press(h, b, x, y) => self.press(h, b, x, y),
            Ev::Release(h, b, x, y) => self.release(h, b, x, y),
            // Letting go ourselves also reports this, perhaps after the next press.
            Ev::Lost if !win::captured() => self.let_go(),
            Ev::Outside => self.outside(),
            Ev::Wheel(h, d, x, y) => self.wheel(h, d, x, y),
            Ev::Key(k) => self.key_down(k),
            Ev::Char(c) => self.typed(c),
            Ev::Ime(ime) => self.ime(ime),
            _ => {}
        }
    }

    // The mouse.

    /// The pointer moved on screen `n`; if the bar is away, see whether it is being called.
    fn at_the_edge(&mut self, n: usize) {
        // What is full screen has the edge to itself: a video has buttons there, and in a game the
        // pointer goes anywhere without being seen.
        if self.screens[n].side == Side::Here || self.waiting(Tick::Reveal) || self.covered.contains(&self.screens[n].m.id) {
            return;
        }
        // While the bar is away, a panel in the middle of the screen hears the pointer too.
        if !self.calls(&self.screens[n]) {
            return;
        }
        let x = self.screens[n].point(self.last.0 - self.screens[n].m.x, 0).0;
        self.screens[n].touched(&self.st, self.motion, x);
        self.after(Tick::Reveal, 30);
    }
    fn moved(&mut self, h: isize, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let pos = (sx, sy);
        self.last = pos;
        if self.switch_cursor.is_some() && pointer_moved(&mut self.switch_cursor, pos) && matches!(self.hover, Some((_, Slot::Sheet, _))) {
            // Re-evaluate hover if a synthetic move already cached the spot under the still cursor.
            self.hover = None;
        }
        if matches!(self.grab, Grab::Window) {
            return self.haul();
        }
        self.at_the_edge(n);
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        match &self.grab {
            Grab::None => {
                self.point(n, Some((x, y)));
                self.point_clip();
            }
            Grab::Press { slot, place, x: px, y: py, take: Some(id), button: Button::Left, .. } => {
                if (x - px).hypot(y - py) > TAKE_DRAG {
                    let (id, slot, place, scale) = (*id, *slot, *place, self.screens[n].scale);
                    self.grab = Grab::None;
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                    self.point(n, None);
                    self.take_out(id, scale);
                }
            }
            Grab::Press { slot, place, x: px, y: py, drag, button, .. } => {
                let far = (x - px).hypot(y - py);
                if *button != Button::Left {
                    return;
                }
                match (slot, drag.clone()) {
                    (_, Some(id)) if far > ISLAND_DRAG && self.panel().is_some_and(What::has_start) && !matches!(slot, Slot::Bar(Island::Apps | Island::Status)) => {
                        let (slot, place) = (*slot, *place);
                        self.hide_tip();
                        self.squeeze(n, slot, false);
                        self.feel(n, slot, place, None);
                        self.point(n, None);
                        self.cancel(Tick::Pins);
                        self.pins_down();
                        let folder = self.st.folder.clone().filter(|_| slot == Slot::Fold);
                        let list = folder.as_ref().and_then(|f| self.st.start_folder(f)).map_or_else(|| crate::views::start::pinned(&self.st), |f| f.apps.clone());
                        self.st.pin_drag = Some(PinDrag { id: id.clone(), list, folder, rests: None, onto: None, at: (n, x, y) });
                        self.grab = Grab::Pin(id, slot);
                        self.drag_pin(n, x, y);
                    }
                    // On the bar itself, or in the panel above it.
                    (_, Some(key)) if far > APP_DRAG && *slot != Slot::Bar(Island::Apps) && (self.is_island(n, *slot) || self.panel() == Some(&What::Quick(Quick::Icons))) => {
                        let (slot, place) = (*slot, *place);
                        self.hide_tip();
                        self.squeeze(n, slot, false);
                        self.feel(n, slot, place, None);
                        self.grab = Grab::Tray(key, h);
                        self.screens[n].let_drop(self.motion);
                        self.drag_tray(n, x, y);
                    }
                    (Slot::Bar(Island::Apps), Some(key)) if far > APP_DRAG => {
                        let place = *place;
                        self.hide_tip();
                        self.feel(n, Slot::Bar(Island::Apps), place, None);
                        self.grab = Grab::App(key, h);
                        self.screens[n].magnify(None, self.motion);
                        self.drag_app(n, x);
                    }
                    (Slot::Pop, Some(key)) if far > APP_DRAG && self.panel() == Some(&What::Widget(Island::Apps)) => {
                        let place = *place;
                        self.hide_tip();
                        self.feel(n, Slot::Pop, place, None);
                        self.grab = Grab::Spare(key, h);
                        self.screens[n].let_drop(self.motion);
                        self.drag_spare(n, x, y);
                    }
                    (Slot::Bar(i), None) if far > ISLAND_DRAG && self.shown.panel.is_none() => {
                        let i = *i;
                        let (place, px) = (*place, *px);
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(i), false);
                        self.feel(n, Slot::Bar(i), place, None);
                        self.screens[n].let_drop(self.motion);
                        let grip = self.screens[n].island(i).map_or(0.0, |r| px - r.cx());
                        self.grab = Grab::Island(i, grip);
                        self.drag_island(n, i, x - grip);
                    }
                    (Slot::Pop, None) if far > WINDOW_DRAG && matches!(self.panel(), Some(What::Windows(_))) => {
                        let (place, px, py) = (*place, *px, *py);
                        let Some((Act::Window(win), r)) = self.screens[n].spot(Slot::Pop, place).map(|(s, r)| (s.act.clone(), r)) else { return };
                        let home = self.screens[n].nest(&self.st).unwrap_or_default();
                        self.feel(n, Slot::Pop, place, None);
                        self.close(false);
                        self.point(n, None);
                        // An earlier press does not count.
                        util::pressed(VK_ESCAPE);
                        self.grab = Grab::Window;
                        self.shown.cargo = Some(Cargo { win, at: self.last, grip: (px - r.x, py - r.y), home, to: None });
                        self.haul();
                    }
                    _ => {}
                }
            }
            Grab::Slide(s, r, thick) => {
                let (s, r, thick) = (s.clone(), *r, *thick);
                self.slide(&s, r, thick, x);
            }
            Grab::Text(f, slot) => {
                let (f, slot) = (*f, *slot);
                self.place_caret(n, slot, f, x, true);
            }
            Grab::App(id, _) => {
                let id = id.clone();
                let edge = self.screens[n].island(Island::Apps).filter(|_| self.open_folder(n).is_some());
                if edge.is_some_and(|r| x < r.x - PULL_OUT / 2.0 || x > r.right() + PULL_OUT / 2.0) {
                    // Out of an open folder it is on the bar again, and still in the hand.
                    self.close(false);
                    self.set(|c| smooth_core::groups::leave(&mut c.bar.app_folders, &id));
                    return;
                }
                // Pulled out of the row, an app takes the whole island with it.
                match self.screens[n].island(Island::Apps).filter(|r| x < r.x - PULL_OUT || x > r.right() + PULL_OUT) {
                    Some(r) => {
                        self.st.onto = None;
                        self.drop_app(n, &id);
                        let grip = (x - r.cx()).clamp(-r.w / 2.0, r.w / 2.0);
                        self.grab = Grab::Island(Island::Apps, grip);
                        self.drag_island(n, Island::Apps, x - grip);
                    }
                    None => self.drag_app(n, x),
                }
            }
            Grab::Island(i, grip) => {
                let (i, grip) = (*i, *grip);
                self.drag_island(n, i, x - grip);
            }
            Grab::Spare(..) => self.drag_spare(n, x, y),
            Grab::Pin(..) => self.drag_pin(n, x, y),
            Grab::Tray(..) => self.drag_tray(n, x, y),
            Grab::Window => {}
        }
    }

    /// The window on the pointer follows it, and where it would go is marked.
    pub fn haul(&mut self) {
        let Some(mut c) = self.shown.cargo else { return };
        // The keyboard belongs to another program, so nobody tells us about its keys.
        self.later(Tick::Haul, 60);
        if util::pressed(VK_ESCAPE) || !wins::exists(c.win) {
            win::capture(None);
            return self.let_go();
        }
        c.at = self.last;
        let (x, y) = c.at;
        let glass = |s: &crate::overlay::Overlay| {
            let (x, y) = s.point(x - s.m.x, y - s.m.y);
            s.hit(&self.st, x, y).is_some()
        };
        let back = c.home.contains(x as f32, y as f32) || self.screens.iter().any(glass);
        c.to = if back { None } else { wins::landing(c.win, x, y) };
        self.shown.cargo = Some(c);
        if self.dirty == 0 {
            // Nothing else has changed, so there is no need to look at everything.
            self.aside();
            for s in &mut self.screens {
                let was = s.carries();
                // On another screen, other windows are behind it.
                if s.haul(&self.st, self.motion, Some(&c), 0).is_err() || s.carries() != was {
                    self.dirty |= topic::VIEW;
                }
            }
        }
    }
    fn drop_window(&mut self) {
        self.dirty |= topic::VIEW;
        let Some((win, to)) = self.shown.cargo.take().and_then(|c| Some((c.win, c.to?))) else { return };
        if wins::move_to(win, &to) {
            if !self.run.hands_off {
                wins::front(win);
            }
            self.after(Tick::Windows, 200);
        } else {
            self.say(tr("This window stays where it is"), tr("It runs as administrator, so Windows does not let others move it."));
        }
    }

    /// The pointer is at a point of screen `n`, or has left it.
    pub fn point(&mut self, n: usize, at: Option<(f32, f32)>) {
        let win = self.screens[n].input;
        let hit = at
            .and_then(|(x, y)| self.screens[n].hit(&self.st, x, y))
            .filter(|(s, _)| if self.shown.menu.is_some() { *s == Slot::Menu } else { *s == Slot::Fold || !self.folded(n) })
            .map(|(s, p)| (win, s, p));
        self.pointer = at.map(|(x, y)| (win, x, y));
        let over_apps = matches!(hit, Some((_, Slot::Bar(Island::Apps), _)));
        let shine = |me: &Self| {
            if let (Some((_, Slot::Bar(i), _)), Some((x, _))) = (hit, at) {
                me.screens[n].shine(i, x);
            }
        };
        if hit == self.hover {
            if let (true, Some((x, _))) = (over_apps, at) {
                self.screens[n].lens_to(x);
            }
            return shine(self);
        }
        let was = std::mem::replace(&mut self.hover, hit);
        // Another surface than before: that one loses its highlight.
        if let Some((w, slot, _)) = was.filter(|w| hit.is_none_or(|h| (h.0, h.1) != (w.0, w.1))) {
            if let Some(k) = self.index(w) {
                let _ = self.screens[k].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, None));
                if slot == Slot::Bar(Island::Apps) {
                    self.screens[k].magnify(None, self.motion);
                }
            }
        }
        if let Some((_, slot, place)) = hit {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
            shine(self);
            if over_apps && !matches!(was, Some((w, Slot::Bar(Island::Apps), _)) if w == win) {
                self.screens[n].magnify(at.map(|a| a.0), self.motion);
            }
        }
        let spot = hit.and_then(|(_, s, p)| self.screens[n].spot(s, p?)).map(|(s, _)| s.clone());
        win::text_cursor(spot.as_ref().is_some_and(|s| s.role == Role::Field));
        // Pointing chooses in the switcher only after the cursor has moved.
        if let (Some(What::Switcher), Some(Act::Window(w))) = (self.panel(), spot.as_ref().map(|s| &s.act)) {
            if self.switch_cursor.is_none() {
                if let Some(i) = self.st.switch.iter().position(|x| x == w).filter(|i| *i != self.st.selected) {
                    self.st.selected = i;
                    self.dirty |= topic::VIEW;
                }
            }
        }
        self.previews(hit, spot.map(|s| (s.act, s.tip)));
    }

    /// Tooltips, and pictures of an app's windows when pointing at it.
    fn previews(&mut self, hit: Option<(isize, Slot, Option<Place>)>, spot: Option<(Act, Option<String>)>) {
        self.hide_tip();
        // Whoever has just called the bar is still looking for something, not pointing at it.
        let calling = self.revealed.is_some() && self.screens.iter().any(|s| self.at_edge(s));
        let rest = match (&spot, hit) {
            (Some((Act::Tray(i), _)), Some((win, slot, _))) if self.point_out(win, slot, *i) => 1300,
            _ if calling => 1000,
            _ => 450,
        };
        let windows = match &spot {
            Some((Act::App(id), _)) if matches!(hit, Some((_, Slot::Bar(_), _))) => self.st.tasks.iter().find(|t| t.id == *id).filter(|t| !t.windows.is_empty()).map(|t| t.id.clone()),
            _ => None,
        };
        if self.soft {
            let over_it = matches!(hit, Some((_, s, _)) if s == Slot::Pop || matches!(s, Slot::Bar(i) if self.panel().and_then(crate::overlay::panel_owner) == Some(i)));
            match (&windows, self.panel()) {
                (Some(a), Some(What::Windows(b))) if a == b => self.cancel(Tick::Unhover),
                // From one app to the next without waiting.
                (Some(_), Some(What::Windows(_))) => {
                    self.cancel(Tick::Unhover);
                    self.after(Tick::Tip, 60);
                }
                _ if over_it => self.cancel(Tick::Unhover),
                _ => self.after(Tick::Unhover, 260),
            }
            if windows.is_none() && spot.as_ref().is_some_and(|s| s.1.is_some()) {
                self.after(Tick::Tip, rest);
            }
        } else if self.shown.panel.is_none() && matches!(spot, Some((Act::Open(What::Shot), _))) {
            // Long enough for a pointer that only passes by.
            self.after(Tick::Tip, 140);
        } else if windows.is_some() && self.shown.panel.is_none() || (windows.is_none() || matches!(self.panel(), Some(What::AppFolder(_)))) && spot.is_some_and(|s| s.1.is_some()) {
            self.after(Tick::Tip, rest);
        }
    }
    /// Tell an icon that the pointer is on it. True if its program may open a window now, for which some take a second.
    fn point_out(&mut self, win: isize, slot: Slot, i: usize) -> bool {
        use smooth_platform::tray;
        let (Some(n), Some(icon)) = (self.index(win), self.st.tray.get(i).cloned()) else { return false };
        let before = tray::windows(&icon).into_iter().filter(|w| !self.popups.0.contains(w)).collect();
        tray::stand(self.screens[n].area_of(&self.st, slot));
        tray::point(&icon, self.last.0, self.last.1);
        let may = icon.own_popup() && !self.popups.1.contains(&icon.pin_key);
        self.pointed = Some((icon, before));
        may
    }
    fn hide_tip(&mut self) {
        self.cancel(Tick::Tip);
        if let Some((icon, before)) = self.pointed.take() {
            // It came late, after our label. Next time we wait for it.
            if self.popups.1.contains(&icon.pin_key) && smooth_platform::tray::windows(&icon).iter().any(|w| !before.contains(w)) {
                self.popups.1.remove(&icon.pin_key);
            }
            smooth_platform::tray::leave(&icon, self.last.0, self.last.1);
        }
        if self.shown.tip.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }
    /// The pointer has rested on something long enough.
    pub fn show_tip(&mut self) {
        let Some((win, slot, Some(place))) = self.hover else { return };
        let Some(n) = self.index(win) else { return };
        if !matches!(self.grab, Grab::None) || self.shown.menu.is_some() {
            return;
        }
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        let mon = self.screens[n].m.id;
        if let (Act::App(id), Slot::Bar(_)) = (&s.act, slot) {
            // In an open folder their names have to do: the pictures would close it.
            if !matches!(self.panel(), Some(What::AppFolder(_))) && self.st.tasks.iter().any(|t| t.id == *id && !t.windows.is_empty()) {
                if self.soft || self.shown.panel.is_none() {
                    self.open_soft(What::Windows(id.clone()), mon, r);
                }
                return;
            }
        }
        if matches!(s.act, Act::Open(What::Shot)) && self.shown.panel.is_none() {
            return self.open_soft(What::Shot, mon, r);
        }
        // Our label is for icons that show nothing of their own.
        if let Some((icon, before)) = self.pointed.as_ref().filter(|p| p.0.own_popup()) {
            let new: Vec<isize> = smooth_platform::tray::windows(icon).into_iter().filter(|w| !before.contains(w)).collect();
            if !new.is_empty() {
                return self.popups.0.extend(new);
            }
            self.popups.1.insert(icon.pin_key.clone());
        }
        if let Some(t) = s.tip.filter(|t| !t.is_empty()) {
            if self.soft {
                self.close(false);
            }
            self.shown.tip = Some(Panel { what: What::Tip(t), monitor: mon, from: r });
            self.dirty |= topic::VIEW;
        }
    }

    fn press(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            // Any other button means "never mind".
            win::capture(None);
            return self.let_go();
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        self.point(n, Some((x, y)));
        self.hide_tip();
        self.show_focus(None);
        let hit = self.screens[n].hit(&self.st, x, y);
        if self.shown.menu.is_some() && !matches!(hit, Some((Slot::Menu, _))) {
            self.leave_menu();
            // The menu was in the way of whatever is under it: this click only closed it.
            return;
        }
        if self.folded(n) && !matches!(hit, Some((Slot::Menu | Slot::Fold, _))) {
            // The same with a folder of Start.
            win::capture(Some(h));
            return self.start_folder(None);
        }
        let Some((slot, place)) = hit else {
            if self.screens[n].on_the_row(&self.st, x, y) {
                // Hold on to the button until it is let go, or the window behind would get that half of the click.
                win::capture(Some(h));
                self.close(true);
            }
            return;
        };
        let Some((spot, r)) = place.and_then(|p| self.screens[n].spot(slot, p)).map(|(s, r)| (s.clone(), r)) else {
            // On an empty part of the bar the right button still means the bar's menu.
            if self.is_island(n, slot) && button == Button::Right {
                self.open_menu(What::Menu(Menu::Bar), self.screens[n].m.id, x, y);
            } else if self.is_island(n, slot) && !self.soft && self.panel().is_some_and(|w| !crate::overlay::in_the_middle(w)) {
                // Between the icons of a pill is beside the panel, too.
                win::capture(Some(h));
                self.close(true);
            } else {
                self.set_field(self.home_field());
            }
            return;
        };
        let place = place.unwrap();
        // A tray right-click hands focus over on release, after the click is confirmed.
        if button != Button::Right || !matches!(spot.alt, Act::TrayMenu(_)) {
            self.resume_tray_input(h);
        }
        // Using a panel that opened by itself makes it stay, and gives it the keyboard.
        if self.soft && button == Button::Left && matches!(spot.act, Act::Field(_)) {
            self.keep_open(h);
        }
        // Back from another window to one of ours that stayed open.
        if slot == Slot::Sheet && matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) && wins::foreground() != h {
            self.keep_open(h);
        }
        win::capture(Some(h));
        self.grab = match (&spot.act, button) {
            (Act::Slide(s), Button::Left) => {
                let thick = spot.r.h > 26.0;
                self.slide(s, r, thick, x);
                Grab::Slide(s.clone(), r, thick)
            }
            (Act::Field(f), Button::Left) => {
                self.set_field(Some(*f));
                self.place_caret(n, slot, *f, x, win::held(VK_SHIFT));
                Grab::Text(*f, slot)
            }
            _ => {
                if button == Button::Left && matches!(slot, Slot::Bar(_)) {
                    self.squeeze(n, slot, true);
                }
                self.feel(n, slot, place, Some((x, y)));
                Grab::Press { win: h, slot, place, label: spot.label.clone(), button, x, y, drag: spot.drag.clone(), take: spot.take }
            }
        };
    }
    /// What was pressed gives way and lights up at that point; `None` when it is let go.
    fn feel(&mut self, n: usize, slot: Slot, place: Place, at: Option<(f32, f32)>) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            s.page.press(cx, place, at.map(|(x, y)| (x - s.rect.x, y - s.rect.y)))?;
            match s.page.spot(place).and_then(|p| p.pic.as_ref()) {
                Some(key) => s.page.poke(cx, key, if at.is_some() { Poke::Down } else { Poke::Up }),
                None => Ok(()),
            }
        });
    }
    /// A panel that has grown out of an island takes its place, but is not the bar.
    fn is_island(&self, n: usize, slot: Slot) -> bool {
        matches!(slot, Slot::Bar(_)) && matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(_)))
    }
    /// The glass gives way a little under the finger.
    fn squeeze(&mut self, n: usize, slot: Slot, down: bool) {
        let on = if down { self.motion.feedback() } else { self.motion.bounce() };
        let island = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(i)) if *i != Island::Apps);
        // Letting go always counts, whatever the island has become since.
        if !down || island && !self.motion.reduced {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |_, s| s.glass.press(down, on));
        }
    }

    fn release(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            self.moved(h, sx, sy);
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let monitor = self.screens[n].m.id;
        let grab = std::mem::replace(&mut self.grab, Grab::None);
        win::capture(None);
        match grab {
            Grab::Press { win, slot, place, label, button: b, .. } if win == h && b == button => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
                let hit = self.screens[n].hit(&self.st, x, y);
                let Some((spot, from)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
                // The page may have changed in the meantime; then this is a different button.
                if hit != Some((slot, Some(place))) || spot.label != label {
                    return;
                }
                let at = At { monitor, slot, from, x, y };
                match button {
                    Button::Left => self.act(spot.act, at),
                    Button::Right => {
                        // The menu is about this one, so the card next to the results should be too.
                        if let Act::Result(i) = spot.act {
                            self.st.selected = i;
                            self.dirty |= topic::SEARCH;
                        }
                        let act = match (&spot.alt, slot) {
                            (Act::None, _) if self.is_island(n, slot) => Act::Open(What::Menu(Menu::Bar)),
                            (Act::TrayMenu(i), _) if win::held(VK_SHIFT) => {
                                let Some(icon) = self.st.tray.get(*i) else { return };
                                let pid = smooth_platform::tray::owner_pid(icon);
                                let end = (pid != 0 && !wins::is_shell(pid)).then_some(pid);
                                Act::Open(What::Menu(Menu::Tray(end, icon.pin_key.clone())))
                            }
                            _ => spot.alt,
                        };
                        self.act(act, at);
                    }
                    Button::Middle => match spot.act {
                        Act::App(id) if slot == Slot::Bar(Island::Apps) && self.st.cfg.bar.middle_click_closes => self.act(Act::CloseApp(id), at),
                        Act::App(id) => self.act(Act::NewWindow(id), at),
                        Act::Window(w) => self.act(Act::CloseWindow(w), at),
                        _ => {}
                    },
                }
            }
            Grab::Press { slot, place, .. } => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::App(id, _) | Grab::Spare(id, _) => self.drop_app(n, &id),
            Grab::Island(..) => {
                self.drop_island();
                // So that it is pointed at anew.
                self.hover = None;
            }
            Grab::Pin(id, slot) => self.drop_pin(n, &id, slot, x, y),
            Grab::Tray(..) => {
                self.drop_tray(n, true);
                self.hover = None;
            }
            Grab::Window => self.drop_window(),
            _ => {}
        }
        // What was pressed may have taken the bar off this screen.
        if let Some(n) = self.screens.iter().position(|s| s.m.id == monitor) {
            self.point(n, Some((x, y)));
        }
    }
    /// The button was released where we could not see it.
    pub fn let_go(&mut self) {
        match std::mem::replace(&mut self.grab, Grab::None) {
            Grab::None => {}
            Grab::Press { win, slot, place, .. } => {
                if let Some(n) = self.index(win) {
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                }
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::App(id, win) | Grab::Spare(id, win) => {
                self.st.onto = None;
                if let Some(n) = self.index(win) {
                    self.drop_app(n, &id);
                }
            }
            Grab::Island(..) => {
                self.shown.held = None;
                self.st.moving = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Window => {
                self.shown.cargo = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Tray(_, win) => {
                if let Some(n) = self.index(win) {
                    self.drop_tray(n, false);
                }
            }
            Grab::Pin(..) => {
                self.cancel(Tick::PinRests);
                self.pins_down()
            }
            Grab::Text(..) => {}
        }
    }

    fn slide(&mut self, s: &Slide, r: Rect, thick: bool, x: f32) {
        let v = if thick { (x - r.x - r.h / 2.0) / (r.w - r.h) } else { (x - r.x) / r.w };
        self.slide_to(s, v.clamp(0.0, 1.0));
    }
    pub fn slide_to(&mut self, s: &Slide, v: f32) {
        match s {
            Slide::Volume => {
                if self.st.sound.muted && v > 0.0 {
                    let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                }
                (self.st.sound.volume, self.st.sound.muted) = (v, false);
                let _ = self.to.audio.send(audio::Cmd::Volume(v));
                self.dirty |= topic::SOUND;
            }
            Slide::App(exe) => {
                for x in self.st.sound.sessions.iter_mut().filter(|x| x.exe == *exe) {
                    x.volume = v;
                }
                let _ = self.to.audio.send(audio::Cmd::Session(exe.clone(), v));
                self.dirty |= topic::SOUND;
            }
            Slide::Brightness(m) => {
                for x in self.st.screens.iter_mut().filter(|x| x.monitor == *m) {
                    x.level = v;
                }
                let _ = self.to.light.send(smooth_platform::power::Cmd::Set(*m, v));
                self.dirty |= topic::SOUND;
            }
            Slide::Seek => {
                if let Some(t) = &mut self.st.track {
                    (t.position, t.at) = (t.duration * v as f64, Instant::now());
                    self.dirty |= topic::MEDIA;
                }
            }
            Slide::IconSize => self.set(|c| c.bar.icon_size = (Bar::ICON_SIZE_MIN + (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN) * v).round()),
        }
    }
    fn slide_end(&mut self, s: &Slide) {
        // A song is moved once, when the finger lifts.
        if let (Slide::Seek, Some(t)) = (s, &self.st.track) {
            let _ = self.to.media.send(smooth_platform::media::Cmd::Seek(t.position));
        }
    }

    /// The folder of the bar that is open on this screen.
    fn open_folder(&self, n: usize) -> Option<String> {
        match self.screens[n].surface(Slot::Bar(Island::Apps)).map(|s| &s.what) {
            Some(What::AppFolder(id)) => Some(id.clone()),
            _ => None,
        }
    }
    fn drag_app(&mut self, n: usize, x: f32) {
        let Grab::App(id, _) = &self.grab else { return };
        let id = id.clone();
        let scale = self.screens[n].scale;
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| {
            // One that has only just come here has no picture yet, and would be nowhere if it was held already.
            if s.page.shows(&id) {
                s.page.held = Some(id.clone());
            }
            s.page.carry(&id, x - s.rect.x, scale)
        });
        let Some(s) = self.screens[n].surface(Slot::Bar(Island::Apps)) else { return };
        let centres: Vec<(String, f32)> = s.page.out.spots.iter().filter_map(|p| Some((p.drag.clone()?, p.r.cx() + s.rect.x))).collect();
        let Some(from) = centres.iter().position(|c| c.0 == id) else { return };
        let all: Vec<f32> = centres.iter().map(|c| c.1).collect();
        let monitor = self.screens[n].m.id;
        let (onto, order) = match self.open_folder(n) {
            // There are no folders in folders.
            Some(f) => {
                let mut ids: Vec<String> = self.st.in_folder(&f, monitor).into_iter().map(|t| t.id).collect();
                let to = drop_index(&all, from, x);
                move_item(&mut ids, from, to);
                (None, (to != from).then_some(ids))
            }
            None => {
                let row = self.st.split_on(monitor, self.screens[n].ctx.apps);
                // It has changed since it was painted.
                if row.bar.len() != centres.len() || row.bar.iter().zip(&centres).any(|(c, p)| c.id() != p.0) {
                    return;
                }
                match groups::drag(&row.bar, &self.st.cfg.bar.app_folders, &all, from, x, crate::views::bar::SLOT) {
                    groups::Drag::On(i) => (Some(row.bar[i].id().to_string()), None),
                    groups::Drag::Order(ids) => (None, Some(row.with_bar(ids))),
                    groups::Drag::Stay => (None, None),
                }
            }
        };
        self.lies_on(onto);
        // The others make room.
        if let Some(ids) = order {
            self.apps_in(&ids);
        }
    }
    fn lies_on(&mut self, onto: Option<String>) {
        if self.st.onto != onto {
            self.st.onto = onto;
            self.dirty |= topic::APPS;
        }
    }
    /// Bring the apps into this order.
    fn apps_in(&mut self, ids: &[String]) {
        let was = self.st.order.clone();
        groups::reorder(&mut self.st.order, ids);
        // Told the same again they would start over, and not arrive while the pointer moves.
        if was != self.st.order {
            self.windows();
        }
    }
    /// The same behind the button for more. Held over the bar, it is on that from then on, if anything there can make room.
    fn drag_spare(&mut self, n: usize, x: f32, y: f32) {
        let Grab::Spare(id, win) = &self.grab else { return };
        let (id, win) = (id.clone(), *win);
        let s = &self.screens[n];
        let row = self.st.split_on(s.m.id, s.ctx.apps);
        let Some(card) = s.surface(Slot::Pop).map(|s| s.rect) else { return };
        let bar = s.island(Island::Apps).filter(|b| (b.x..b.right()).contains(&x) && crate::views::on_the_bar(card, *b, y));
        let mut on_bar = None;
        if let Some(bar) = bar {
            let cells: Vec<(String, f32)> = s.surface(Slot::Bar(Island::Apps)).map_or(vec![], |s| s.page.out.spots.iter().filter_map(|p| Some((p.drag.clone()?, p.r.cx() + bar.x))).collect());
            // Over the middle of one it lies on that, and nobody has to go. Otherwise the one it is meant for might.
            let near = |c: &&(String, f32)| !start::is_folder(&id) && (x - c.1).abs() <= crate::views::bar::SLOT * 0.36;
            on_bar = cells.iter().find(near).map(|c| c.0.clone());
            let at = cells.iter().filter(|c| c.1 < x).count();
            if let Some(ids) = row.onto_bar(&id, at).filter(|_| on_bar.is_none()) {
                self.lies_on(None);
                self.close(false);
                self.grab = Grab::App(id, win);
                return self.apps_in(&ids);
            }
        }
        let scale = s.scale;
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Pop, |_, s| {
            s.page.held = Some(id.clone());
            s.page.carry_to(&id, x - s.rect.x, y - s.rect.y, scale)
        });
        if bar.is_some() {
            return self.lies_on(on_bar);
        }
        // It has changed since it was painted.
        let painted = self.screens[n].surface(Slot::Pop).is_some_and(|s| s.page.out.spots.iter().filter_map(|p| p.drag.as_deref()).eq(row.rest.iter().map(|c| c.id())));
        if !painted {
            return;
        }
        let under = self.pin_under(n, Slot::Pop, x, y).filter(|u| u.0 != id);
        let folders = &self.st.cfg.bar.app_folders;
        let home = |a: &str| start::home(folders, a).map(|f| f.id.clone()).or_else(|| start::is_folder(a).then(|| a.to_string()));
        let (onto, order) = match under {
            // There are no folders in folders, and it is no news to be in the same one.
            Some((on, Drop::Onto, _)) if !start::is_folder(&id) && (home(&id).is_none() || home(&id) != home(&on)) => (Some(on), None),
            Some((on, _, after)) => (None, row.moved(&id, &on, after)),
            None => (None, None),
        };
        self.lies_on(onto);
        if let Some(ids) = order {
            self.apps_in(&ids);
        }
    }
    fn drop_app(&mut self, n: usize, id: &str) {
        for slot in [Slot::Bar(Island::Apps), Slot::Pop] {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |_, s| s.page.held = None);
        }
        self.dirty |= topic::APPS;
        // Onto one that has only stepped out of its folder: that means the folder.
        let folders = &self.st.cfg.bar.app_folders;
        let onto = self.st.onto.take().map(|on| start::home(folders, &on).map_or(on, |f| f.id.clone()));
        // What is in a folder is pinned.
        let new: Vec<&str> = onto.iter().flat_map(|on| [on.as_str(), id]).filter(|a| !start::is_folder(a)).collect();
        let pins: Vec<String> = self.st.order.iter().filter(|o| self.st.pins().contains(o) || new.contains(&o.as_str())).cloned().collect();
        if pins != self.st.pins() {
            self.set(|c| c.bar.pins = Some(pins));
        }
        if let Some(on) = onto {
            self.set(|c| {
                groups::join(&mut c.bar.app_folders, id, &on);
            });
        }
    }
    /// The pin under the pointer, which part of it, and whether that is its far half.
    fn pin_under(&self, n: usize, slot: Slot, x: f32, y: f32) -> Option<(String, Drop, bool)> {
        let (_, place) = self.screens[n].hit(&self.st, x, y).filter(|h| h.0 == slot)?;
        let (spot, r) = self.screens[n].spot(slot, place?)?;
        let part = (x - r.x) / r.w;
        let how = match part {
            p if p < 0.25 => Drop::Before,
            p if p > 0.75 => Drop::After,
            _ => Drop::Onto,
        };
        Some((spot.drag.clone()?, how, part > 0.5))
    }
    /// The icon follows the pointer, and the others make room where it would go.
    fn drag_tray(&mut self, n: usize, x: f32, y: f32) {
        let Grab::Tray(key, _) = &self.grab else { return };
        let Some(now) = self.screens[n].tray_drag(&self.st, key, x, y) else { return };
        if self.st.tray_drag.as_ref() != Some(&now) {
            self.st.tray_drag = Some(now);
            self.dirty |= topic::TRAY;
        }
        self.screens[n].hold_tray(&self.st, self.motion, (x, y), false);
    }
    /// The glass it is on now has just got it, and does not know yet where the pointer is.
    pub fn tray_painted(&mut self) {
        let Grab::Tray(_, win) = &self.grab else { return };
        if let Some(n) = self.index(*win) {
            let at = self.screens[n].desktop_point(self.last.0, self.last.1);
            self.screens[n].hold_tray(&self.st, self.motion, at, true);
        }
    }
    /// Let go of it: it stays there, or goes back to where it was.
    fn drop_tray(&mut self, n: usize, keep: bool) {
        if let Some(d) = self.st.tray_drag.as_mut().filter(|d| d.away) {
            (d.to_bar, d.at) = (false, usize::MAX);
        }
        self.screens[n].drop_tray();
        let (loose, pinned) = crate::views::bar::tray_rows(&self.st, self.screens[n].m.id);
        let keys = |v: Vec<usize>| -> Vec<String> { v.into_iter().map(|i| self.st.tray[i].pin_key.clone()).collect() };
        let (loose, pinned) = (keys(loose), keys(pinned));
        self.dirty |= topic::TRAY;
        if self.st.tray_drag.take().is_some() && keep {
            let change = self.st.tray_change(self.screens[n].m.id, move |t| smooth_core::tray::settle(&mut t.pins, &mut t.order, &mut t.all, &loose, &pinned));
            self.set(|c| change(c));
        }
    }
    /// The pin follows the pointer, and the others make room.
    fn drag_pin(&mut self, n: usize, x: f32, y: f32) {
        let Grab::Pin(id, slot) = &self.grab else { return };
        let (id, slot) = (id.clone(), *slot);
        let under = self.pin_under(n, slot, x, y).filter(|u| u.0 != id);
        let Some(d) = &mut self.st.pin_drag else { return };
        // There are no folders in folders.
        let single = d.folder.is_none() && !start::is_folder(&id);
        let order = d.list.clone();
        d.at = (n, x, y);
        // Only passing over the middle of one means nothing yet.
        let rests = match under {
            Some((on, Drop::Onto, _)) if single => Some(on),
            Some((on, _, after)) => {
                start::move_to(&mut d.list, &id, &on, after);
                None
            }
            None => None,
        };
        let again = d.list != order;
        let new = d.rests != rests;
        if new {
            (d.rests, d.onto) = (rests, None);
        }
        let waits = d.rests.is_some();
        match (new, waits) {
            (true, true) => self.later(Tick::PinRests, 260),
            (true, false) => self.cancel(Tick::PinRests),
            _ => {}
        }
        self.pins(n, slot, Some((x, y)), again);
    }
    /// Long enough over another one: letting go would put both into a folder.
    pub fn pin_rests(&mut self) {
        let Grab::Pin(_, slot) = &self.grab else { return };
        let slot = *slot;
        let Some(d) = &mut self.st.pin_drag else { return };
        d.onto = d.rests.clone();
        let (n, x, y) = d.at;
        self.pins(n, slot, Some((x, y)), false);
    }
    /// Show the pins as they are now. `at`: where the moved one is held.
    fn pins(&mut self, n: usize, slot: Slot, at: Option<(f32, f32)>, again: bool) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let what = s.what.clone();
            s.page.pins(cx, &what, at.map(|(x, y)| (x - s.rect.x, y - s.rect.y)), again)
        });
    }
    /// The pins are part of their page again.
    pub fn pins_down(&mut self) {
        if self.st.pin_drag.take().is_none() {
            return;
        }
        for n in 0..self.screens.len() {
            for slot in [Slot::Fold, Slot::Pop, Slot::Bar(Island::Pill)] {
                self.pins(n, slot, None, true);
            }
        }
    }
    fn drop_pin(&mut self, n: usize, id: &str, slot: Slot, x: f32, y: f32) {
        self.cancel(Tick::PinRests);
        let under = self.pin_under(n, slot, x, y).filter(|u| u.0 != id);
        let Some(d) = &mut self.st.pin_drag else { return };
        if let (None, Some((on, _, after))) = (&d.onto, under) {
            // Let go before it lay on that one: next to it, then.
            start::move_to(&mut d.list, id, &on, after);
        }
        let d = d.clone();
        let now = crate::views::start::pinned(&self.st);
        let out = d.folder.is_some() && self.screens[n].surface(slot).is_some_and(|s| !s.rect.contains(x, y));
        if out || d.onto.is_some() {
            // It is somewhere else now.
            self.pins_down();
            return self.set(|c| {
                c.bar.arrange(&now, |pins, folders| match &d.onto {
                    Some(on) => {
                        start::dropped(pins, folders, id, on, Drop::Onto, tr("New folder"));
                    }
                    None => start::take_out(pins, folders, id),
                })
            });
        }
        self.set(|c| {
            c.bar.arrange(&now, |pins, folders| match &d.folder {
                None => *pins = d.list.clone(),
                Some(f) => folders.iter_mut().filter(|x| x.id == *f).for_each(|x| x.apps = d.list.clone()),
            })
        });
        self.pins(n, slot, None, true);
        self.later(Tick::Pins, 420);
    }
    /// `x`: where the middle of the island is held.
    fn drag_island(&mut self, n: usize, i: Island, x: f32) {
        if self.shown.menu.is_some() {
            return;
        }
        let Some(w) = self.screens[n].island(i).map(|r| r.w) else { return };
        let ctx = self.screens[n].ctx;
        let (width, mon) = (ctx.w, ctx.monitor);
        // It stays on the screen, whole.
        let end = crate::layout::MARGIN + w / 2.0;
        let x = x.clamp(end, (width - end).max(end));
        let mut order = self.st.order_on(mon).to_vec();
        let mut others: Vec<(Island, f32)> = self.screens[n].bar.iter().filter(|b| b.0 != i).map(|b| (b.0, b.1.rect.w)).collect();
        let place = |k: Island| self.st.order_on(mon).iter().position(|o| *o == k);
        others.sort_by_key(|o| place(o.0));
        let there = |z: Zone| -> Vec<Island> { others.iter().map(|o| o.0).filter(|o| crate::layout::zone_of(&self.st, mon, *o) == z).collect() };
        let now = |z: Zone| (crate::layout::zone_of(&self.st, mon, i) == z).then(|| there(z).iter().filter(|o| place(**o) < place(i)).count());
        let (zone, at) = crate::layout::aim(&self.st, ctx, &others, x, w, now);
        // In the list it goes next to those it will stand next to.
        let mates = there(zone);
        order.retain(|o| *o != i);
        let next = mates.get(at).and_then(|k| order.iter().position(|o| o == k));
        let last = mates.last().and_then(|k| order.iter().position(|o| o == k)).map(|k| k + 1);
        order.insert(next.or(last).unwrap_or(order.len()), i);
        self.st.moving = Some((mon, i, zone));
        self.shown.held = Some((mon, i, x));
        self.dirty |= topic::VIEW;
        if order != self.st.order_on(mon) {
            self.arrange(mon, |b| b.order = order);
        }
    }
    fn drop_island(&mut self) {
        self.shown.held = None;
        self.dirty |= topic::VIEW;
        let Some((mon, i, zone)) = self.st.moving.take() else { return };
        if crate::layout::zone_of(&self.st, mon, i) != zone {
            self.arrange(mon, |b| {
                b.zones.insert(i, zone);
            });
        }
    }
    /// Change the islands of one screen. Screens that are like the main one follow it.
    fn arrange(&mut self, monitor: isize, f: impl FnOnce(&mut smooth_core::config::Islands)) {
        let screen = self.st.display_key(monitor).map(str::to_string);
        self.set(|c| c.bar.arrange_islands(screen.as_deref(), f));
    }

    fn wheel(&mut self, h: isize, delta: i32, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let Some((slot, _)) = self.screens[n].hit(&self.st, x, y).filter(|h| matches!(h.0, Slot::Menu | Slot::Fold) || !self.folded(n)) else { return };
        if let Some(What::Island(i @ (Island::Pill | Island::Status))) = self.screens[n].surface(slot).map(|s| &s.what) {
            if !self.screens[n].turns_volume(&self.st, *i, x) {
                self.turned = 0;
                return;
            }
            // Fine wheels send many small steps.
            self.turned += delta;
            let steps = self.turned / 60;
            if steps != 0 {
                self.turned -= steps * 60;
                self.volume(steps);
            }
            return;
        }
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let what = s.what.clone();
            s.page.scroll(cx, &what, x - s.rect.x, -delta as f32 / 120.0 * NOTCH)
        });
        self.hover = None;
        self.point(n, Some((x, y)));
        self.point_clip();
    }
    /// Louder or quieter, and show how much.
    pub fn volume(&mut self, steps: i32) {
        let _ = self.to.audio.send(audio::Cmd::Step(steps));
        self.st.sound.volume = (self.st.sound.volume + steps as f32 / 100.0).clamp(0.0, 1.0);
        if steps > 0 {
            self.st.sound.muted = false;
        }
        self.volume_shown();
    }
    pub fn volume_shown(&mut self) {
        self.st.volume_until = Some(Instant::now() + crate::state::LOUD);
        self.dirty |= topic::SOUND;
    }

    // Text.

    /// The field that has the caret when nothing else does.
    fn home_field(&self) -> Option<Field> {
        match self.panel()? {
            What::Start | What::Hub => Some(Field::Search),
            What::Clips => Some(Field::Clips),
            _ => None,
        }
    }
    fn composing(&self) -> bool {
        self.st.field.and_then(|f| self.st.drafts.get(&f)).is_some_and(TextBox::composing)
    }
    fn cancel_ime(&mut self) {
        if let Some(f) = self.st.field {
            if let Some(t) = self.st.drafts.get_mut(&f) {
                if t.preedit.take().is_some() {
                    self.dirty |= topic::EDIT;
                }
            }
        }
        if let Some((n, _)) = self.front() {
            win::cancel_ime(self.screens[n].input);
        }
    }
    pub fn set_field(&mut self, f: Option<Field>) {
        if self.st.field == f {
            return;
        }
        self.cancel_ime();
        self.commit_field();
        self.st.field = f;
        if let Some(f) = f {
            self.st.drafts.entry(f).or_default();
        }
        self.dirty |= topic::EDIT;
    }
    fn place_caret(&mut self, n: usize, slot: Slot, f: Field, x: f32, select: bool) {
        if self.composing() {
            self.cancel_ime();
        }
        let Some((left, size)) = self.screens[n].surface(slot).and_then(|s| s.page.edit(f).map(|(r, q)| (r.x + s.rect.x, q))) else { return };
        let sh = self.gfx.shared.clone();
        let Some(t) = self.st.drafts.get_mut(&f) else { return };
        let shown = if f == Field::WifiPassword { "•".repeat(t.len()) } else { t.text.clone() };
        t.place(sh.char_at(&shown, size, 400, x - left), select);
        self.dirty |= topic::EDIT;
    }
    /// Typing into a field; `true` when it changed the text.
    fn edit_key(&mut self, f: Field, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let host = self.link_host();
        let t = self.st.drafts.entry(f).or_default();
        let before = t.text.clone();
        match k {
            VK_LEFT => t.go(if ctrl { Move::WordLeft } else { Move::Left }, shift),
            VK_RIGHT => t.go(if ctrl { Move::WordRight } else { Move::Right }, shift),
            VK_HOME => t.go(Move::Start, shift),
            VK_END => t.go(Move::End, shift),
            VK_BACK => t.delete(if ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => t.delete(if ctrl { Move::WordRight } else { Move::Right }),
            VK_A if ctrl => t.select_all(),
            VK_C | VK_X | VK_INSERT if ctrl => {
                let s = t.selected();
                // A password is never copied out.
                if !s.is_empty() && f != Field::WifiPassword {
                    clipboard::write(host, &clipboard::Clip::Text(s));
                    if k == VK_X {
                        t.insert("");
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(clipboard::Clip::Text(s)) = clipboard::read(host) {
                    t.insert(&s);
                }
            }
            _ => return false,
        }
        self.dirty |= topic::EDIT;
        self.st.drafts[&f].text != before
    }
    pub fn ime(&mut self, ime: win::Ime) {
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        match ime {
            win::Ime::Preedit(s, cursor) => {
                self.st.drafts.entry(f).or_default().set_preedit(&s, cursor);
                self.dirty |= topic::EDIT;
            }
            win::Ime::Commit(s) => {
                let changed = !s.is_empty();
                self.st.drafts.entry(f).or_default().commit_preedit(&s);
                self.dirty |= topic::EDIT;
                if changed {
                    self.edited(f);
                }
            }
            win::Ime::End => {
                if let Some(t) = self.st.drafts.get_mut(&f) {
                    if t.preedit.take().is_some() {
                        self.dirty |= topic::EDIT;
                    }
                }
            }
        }
    }
    pub fn typed(&mut self, c: char) {
        if self.key_used || c.is_control() || win::held(VK_CONTROL) && !win::held(VK_MENU) {
            return;
        }
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        self.st.drafts.entry(f).or_default().insert(c.encode_utf8(&mut [0; 4]));
        self.dirty |= topic::EDIT;
        self.edited(f);
    }
    /// The text of a field is different now.
    pub fn edited(&mut self, f: Field) {
        match f {
            Field::Search => {
                self.st.folder = None;
                (self.st.results, self.st.selected) = (crate::search::results(&self.st, self.st.draft(f)), 0);
                self.later(Tick::Files, 120);
                self.dirty |= topic::SEARCH;
            }
            Field::Town => self.later(Tick::Towns, 350),
            Field::Filter => self.filter_switcher(),
            Field::Clips => self.first_clip(),
            _ => {}
        }
    }

    // The keyboard.

    fn key_down(&mut self, k: u16) {
        let k = VIRTUAL_KEY(k);
        self.key_used = false;
        if self.composing() {
            return;
        }
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        if self.shown.panel.is_none() && self.shown.menu.is_none() {
            return;
        }
        let menu = self.shown.menu.is_some();
        let searching = self.panel().is_some_and(What::has_start) && !self.st.draft(Field::Search).trim().is_empty();
        match k {
            VK_ESCAPE if menu => return self.leave_menu(),
            VK_ESCAPE if self.panel().is_some_and(What::has_start) && !searching && self.st.folder.is_some() => return self.start_folder(None),
            VK_ESCAPE => {
                match self.st.field {
                    Some(f) if !self.st.draft(f).is_empty() && matches!(f, Field::Search | Field::Filter | Field::Clips) => {
                        self.st.drafts.insert(f, TextBox::default());
                        self.dirty |= topic::EDIT;
                        self.edited(f);
                    }
                    Some(Field::WifiPassword) => {
                        self.set_field(None);
                        self.forget_password();
                        self.dirty |= topic::VIEW;
                    }
                    _ => self.close(true),
                }
                return;
            }
            _ if self.clips_key(k, ctrl) => return,
            VK_TAB => return self.step(if shift { -1 } else { 1 }),
            VK_UP | VK_DOWN if menu => return self.step(if k == VK_UP { -1 } else { 1 }),
            VK_UP | VK_DOWN if searching && self.focus.is_none() => {
                let n = self.st.results.len().min(crate::views::start::ROWS);
                if n > 0 {
                    self.st.selected = (self.st.selected + if k == VK_UP { n - 1 } else { 1 }) % n;
                    self.dirty |= topic::SEARCH;
                }
                return;
            }
            VK_RETURN if self.focus.is_none() => {
                if searching {
                    let hit = self.st.results.get(self.st.selected).cloned();
                    if let Some(h) = hit {
                        let admin = h.more.iter().find(|m| ctrl && matches!(m.2, Act::Admin(_))).map(|m| m.2.clone());
                        self.act(admin.unwrap_or(h.act), self.keyboard());
                    }
                } else if let Some(f) = self.st.field {
                    self.submit(f);
                } else if let Some(What::Welcome(n)) = self.panel() {
                    let next = if *n < 2 { Act::Open(What::Welcome(n + 1)) } else { Act::Close };
                    self.act(next, self.keyboard());
                }
                return;
            }
            VK_RETURN | VK_SPACE if self.focus.is_some() => {
                self.key_used = true;
                return self.press_focus(false);
            }
            VK_APPS | VK_F10 if (k == VK_APPS || shift) && !menu => return self.press_focus(true),
            _ => {}
        }
        if let (Some(f), None) = (self.st.field, self.focus) {
            if self.edit_key(f, k, ctrl, shift) {
                self.edited(f);
            }
            if !matches!(k, VK_UP | VK_DOWN) {
                return;
            }
        }
        match k {
            VK_LEFT | VK_RIGHT if self.nudge(if k == VK_LEFT { -0.05 } else { 0.05 }) => {}
            VK_LEFT => self.go(-1.0, 0.0),
            VK_RIGHT => self.go(1.0, 0.0),
            VK_UP => self.go(0.0, -1.0),
            VK_DOWN => self.go(0.0, 1.0),
            _ => {}
        }
    }
    /// An action started from the keyboard happens on the open panel.
    pub fn keyboard(&self) -> At {
        let monitor = self.shown.panel.as_ref().map_or(self.st.monitor, |p| p.monitor);
        let r = self.screens.iter().find(|s| s.m.id == monitor).and_then(|s| s.island(Island::Pill)).unwrap_or_default();
        At { monitor, slot: Slot::Pop, from: r, x: r.cx(), y: r.y }
    }
    /// The surface that has the keyboard.
    pub fn front(&self) -> Option<(usize, Slot)> {
        let p = self.shown.menu.as_ref().or(self.shown.panel.as_ref())?;
        let n = self.screens.iter().position(|s| s.m.id == p.monitor)?;
        let slot = [Slot::Menu, Slot::Fold, Slot::Sheet, Slot::Pop].into_iter().find(|s| self.screens[n].surface(*s).is_some());
        Some((n, slot.or_else(|| crate::overlay::grows_from(&self.st, &p.what).map(Slot::Bar))?))
    }
    /// Move the focus along the reading order.
    fn step(&mut self, by: isize) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all = s.page.order();
        if all.is_empty() {
            return;
        }
        let now = self.focus.filter(|f| f.1 == slot).and_then(|f| all.iter().position(|p| *p == f.2));
        let next = match now {
            Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
            None if by < 0 => all.len() - 1,
            // From a field to what comes after it.
            None => {
                let field = self.st.field.and_then(|f| all.iter().position(|p| matches!(s.page.spot(*p).map(|s| &s.act), Some(Act::Field(g)) if *g == f)));
                field.map_or(0, |i| (i + 1) % all.len())
            }
        };
        self.focus_on(n, slot, all[next]);
    }
    /// Move the focus to the nearest place in a direction.
    fn go(&mut self, dx: f32, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all: Vec<(Place, Rect)> = s.page.order().into_iter().filter_map(|p| Some((p, s.page.place(p)?))).collect();
        let here = match self.focus.filter(|f| f.1 == slot).and_then(|f| s.page.place(f.2)) {
            Some(r) => r,
            None => match self.st.field.and_then(|f| s.page.edit(f)) {
                Some((r, _)) => r,
                None => return self.step(1),
            },
        };
        let best = all
            .into_iter()
            .filter_map(|(p, r)| {
                let (ox, oy) = (r.cx() - here.cx(), r.cy() - here.cy());
                let (along, across) = if dx != 0.0 { (ox * dx, (oy.abs() - (r.h + here.h) / 2.0).max(0.0)) } else { (oy * dy, (ox.abs() - (r.w + here.w) / 2.0).max(0.0)) };
                let edge = if dx != 0.0 { along - (r.w + here.w) / 2.0 } else { along - (r.h + here.h) / 2.0 };
                (edge > -4.0 && along > 1.0).then(|| (p, edge.max(0.0) + across * 3.0 + if dx != 0.0 { oy.abs() } else { ox.abs() } * 0.2))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((p, _)) = best {
            self.focus_on(n, slot, p);
        }
    }
    fn focus_on(&mut self, n: usize, slot: Slot, p: Place) {
        let act = self.screens[n].spot(slot, p).map(|s| s.0.act.clone());
        if let Some(Act::Field(f)) = act {
            // A field shows its own caret.
            self.show_focus(None);
            self.set_field(Some(f));
            return;
        }
        if self.st.field.is_some() && self.st.field != self.home_field() {
            self.set_field(None);
        }
        self.show_focus(Some((self.screens[n].input, slot, p)));
    }
    pub fn show_focus(&mut self, f: Option<(isize, Slot, Place)>) {
        if f.is_none() && self.focus.is_none() {
            return;
        }
        if let Some((w, slot, _)) = self.focus.filter(|o| f.is_none_or(|n| (n.0, n.1) != (o.0, o.1))) {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), None));
            }
        }
        self.focus = f;
        if let Some((w, slot, p)) = f {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), Some(p)));
                self.focus_name = self.screens[n].spot(slot, p).map(|s| s.0.label.clone()).unwrap_or_default();
            }
        }
        crate::uia::focused(self);
    }
    fn press_focus(&mut self, menu: bool) {
        let Some((w, slot, p)) = self.focus else { return };
        let Some(n) = self.index(w) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, p).map(|(s, r)| (s.clone(), r)) else { return };
        // Shift+F10 opens the normal menu, never the Shift+right click action (End task).
        let act = if menu { s.alt } else { s.act };
        let (x, y) = if matches!(act, Act::Tray(_) | Act::TrayMenu(_)) { r.center_point() } else { (r.x, r.bottom()) };
        self.act(act, At { monitor: self.screens[n].m.id, slot, from: r, x, y });
    }
    /// Arrow keys on a slider change it.
    fn nudge(&mut self, by: f32) -> bool {
        let Some((w, slot, p)) = self.focus else { return false };
        let Some(n) = self.index(w) else { return false };
        let Some((Act::Slide(s), v)) = self.screens[n].spot(slot, p).map(|(s, _)| (s.act.clone(), s.value)) else { return false };
        self.slide_to(&s, (v + by).clamp(0.0, 1.0));
        self.slide_end(&s);
        true
    }
    /// After repainting: places have new numbers or are gone, and pages may be new.
    pub fn check_focus(&mut self) {
        // A list changed under its chrome: a place kept by number would be another control.
        let swapped: Vec<(isize, Slot)> = self.screens.iter_mut().flat_map(|s| s.swapped().into_iter().map(move |slot| (s.input, slot))).collect();
        if let Some((w, slot, p)) = self.focus.filter(|f| swapped.contains(&(f.0, f.1))) {
            // The tab that was pressed is still there, and the keyboard goes on from it.
            let name = self.index(w).and_then(|n| self.screens[n].spot(slot, p)).map(|s| s.0.label.as_str());
            if name != Some(self.focus_name.as_str()) {
                self.show_focus(None);
            }
        }
        if self.hover.is_some_and(|h| swapped.contains(&(h.0, h.1))) {
            self.hover = None;
        }
        if std::mem::take(&mut self.focus_tray) && self.tray_in_panel() && self.shown.menu.is_none() {
            if let Some((n, slot)) = self.front() {
                let p = self.screens[n].surface(slot).and_then(|s| first_tray(s.page.order().into_iter().filter_map(|p| Some((p, &s.page.spot(p)?.act)))));
                if let Some(p) = p {
                    self.focus_on(n, slot, p);
                }
            }
        } else if let Some((w, slot, p)) = self.focus {
            let there = self.index(w).is_some_and(|n| self.screens[n].spot(slot, p).is_some());
            self.show_focus(there.then_some((w, slot, p)));
        }
        if let (Some((w, x, y)), Grab::None) = (self.pointer, &self.grab) {
            if let Some(n) = self.index(w) {
                let over = self.hover;
                let hit = self.screens[n].hit(&self.st, x, y).map(|(s, p)| (w, s, p));
                if hit == over {
                    if let Some((_, slot, place)) = over {
                        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
                    }
                } else {
                    self.point(n, Some((x, y)));
                }
            }
        }
        if self.st.field.is_some() {
            if let Some((n, slot)) = self.front() {
                let s = &self.screens[n];
                if let Some(r) = s.surface(slot).and_then(|f| Some(f.page.caret()?.offset(f.rect.x, f.rect.y))) {
                    let r = crate::surface::px(r, s.scale);
                    win::caret(s.input, r.x as i32 - s.input_bounds.0, r.y as i32 - s.input_bounds.1, r.h as i32);
                }
            }
        }
    }

    // Keys pressed anywhere, from the hook.

    pub fn key(&mut self, k: keys::Key) {
        use keys::Key;
        let toggle = |a: &mut App, w: What, any: bool| {
            let here = a.here();
            let shown = a.merged(w.clone(), here);
            let open = a.shown.panel.as_ref().filter(|_| !a.soft).map(|p| (&p.what, p.monitor));
            match answer(open, &shown, here, any) {
                Answer::Close => a.close(true),
                Answer::Open => a.open(w, Some(here), None),
                Answer::Move => {
                    // The keyboard goes back to the same window as before.
                    let before = a.before;
                    a.close(false);
                    a.before = before;
                    a.open(w, Some(here), None)
                }
            }
        };
        match k {
            Key::Win => toggle(self, What::Start, true),
            Key::Search => toggle(self, What::Start, false),
            Key::Clips => toggle(self, What::Clips, false),
            Key::Sound => toggle(self, What::Quick(Quick::Sound), false),
            Key::Quick => toggle(self, What::Quick(Quick::Main), false),
            Key::Notifications => {
                // The same as the bell on the bar.
                let open = self.panel().is_some_and(What::has_home);
                let there = self.st.tab == Tab::Notes && self.st.front == Front::Notes;
                (self.st.front, self.st.tab) = (Front::Notes, Tab::Notes);
                self.st.month &= open && there;
                if open && !there {
                    self.set_field(None);
                    self.open(What::Home, Some(self.here()), None);
                } else {
                    toggle(self, What::Home, false);
                }
            }
            Key::Tray => {
                self.open(What::Quick(Quick::Icons), Some(self.here()), None);
                // The icons only have places once the panel has been painted.
                self.focus_tray = true;
            }
            Key::App(n, new) => {
                // Counted along the bar of the main screen, whatever the others show.
                let at = At { monitor: self.st.main, ..self.keyboard() };
                let room = self.screen(at.monitor).map_or(usize::MAX, |s| s.ctx.apps);
                match self.st.split_on(at.monitor, room).all().nth(n) {
                    Some(Cell::App(t)) => self.act(if new { Act::NewWindow(t.id.clone()) } else { Act::App(t.id.clone()) }, at),
                    Some(Cell::Folder(id, _)) => self.act(Act::AppFolder(id.clone()), at),
                    None => {}
                }
            }
            Key::VolumeUp => self.volume(2),
            Key::VolumeDown => self.volume(-2),
            Key::Mute => {
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.st.sound.muted ^= true;
                self.volume_shown();
            }
            Key::Switch(back) => {
                if self.st.switch.is_empty() {
                    self.windows();
                    let stacked: Vec<isize> = self.st.wins.iter().map(|w| w.hwnd).collect();
                    self.switch_all = smooth_core::tasks::by_use(&stacked, &self.st.used);
                    self.st.switch = self.switch_all.clone();
                    self.st.selected = 0;
                    self.st.drafts.remove(&Field::Filter);
                    // A quick press switches at once, without showing anything.
                    self.after(Tick::Switcher, 90);
                }
                self.choose(if back { -1 } else { 1 });
            }
            Key::Native(k, shift) => self.native(VIRTUAL_KEY(k), shift),
            Key::SwitchKey(k) => self.switch_key(VIRTUAL_KEY(k)),
            Key::SwitchDone => {
                let to = self.st.switch.get(self.st.selected).copied();
                self.end_switch(to.is_none());
                if let Some(h) = to {
                    wins::activate(h);
                }
            }
        }
    }
    /// What Windows does with Win and a letter. Only asked for when Windows did not get to see the keys.
    fn native(&mut self, k: VIRTUAL_KEY, shift: bool) {
        let program = match k {
            VK_L => return util::session::lock(),
            VK_UP | VK_DOWN => return wins::resize(wins::foreground(), k == VK_UP),
            VK_S if shift => "ms-screenclip:",
            VK_G => "ms-gamebar:",
            VK_I => "ms-settings:",
            VK_P => "DisplaySwitch.exe",
            VK_E => "explorer.exe",
            VK_R => {
                self.close(false);
                return util::thread("run", || {
                    taskbar::run_dialog();
                });
            }
            VK_D | VK_M => return self.show_desktop(),
            _ => return,
        };
        self.close(false);
        util::thread("open", move || {
            util::run(program, "", false);
        });
    }
    fn choose(&mut self, by: isize) {
        let n = self.st.switch.len();
        if n > 0 {
            self.st.selected = (self.st.selected as isize + by).rem_euclid(n as isize) as usize;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_switcher(&mut self) {
        if keys::SWITCHING.load(Relaxed) && !self.switch_all.is_empty() {
            self.open(What::Switcher, Some(self.here()), None);
        }
    }
    fn end_switch(&mut self, back: bool) {
        if self.panel() == Some(&What::Switcher) {
            self.close(back);
        } else {
            self.clear_switch();
        }
    }
    pub fn clear_switch(&mut self) {
        self.cancel(Tick::Switcher);
        keys::SWITCHING.store(false, Relaxed);
        self.st.switch.clear();
        self.switch_all.clear();
    }
    fn switch_key(&mut self, k: VIRTUAL_KEY) {
        let filter = !self.st.draft(Field::Filter).is_empty();
        match k {
            VK_ESCAPE => return self.end_switch(true),
            VK_LEFT => return self.choose(-1),
            VK_RIGHT => return self.choose(1),
            VK_UP | VK_DOWN => return self.go_switcher(if k == VK_UP { -1.0 } else { 1.0 }),
            VK_DELETE => {
                if let Some(h) = self.st.switch.get(self.st.selected).copied() {
                    wins::close(h);
                    self.st.wins.retain(|x| x.hwnd != h);
                    self.st.switch.retain(|x| *x != h);
                    self.switch_all.retain(|x| *x != h);
                    self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                    self.dirty |= topic::ALL;
                }
                return;
            }
            VK_RETURN => return self.key(keys::Key::SwitchDone),
            VIRTUAL_KEY(0x31..=0x39) if !filter => {
                let i = (k.0 - VK_1.0) as usize;
                if i < self.st.switch.len() {
                    self.st.selected = i;
                    self.key(keys::Key::SwitchDone);
                }
                return;
            }
            VK_BACK => self.st.drafts.entry(Field::Filter).or_default().delete(Move::Left),
            _ => {
                let c = unsafe { char::from_u32(MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_CHAR) & 0xffff) };
                let Some(c) = c.filter(|c| c.is_alphanumeric() || *c == ' ') else { return };
                self.st.drafts.entry(Field::Filter).or_default().insert(&c.to_lowercase().to_string());
            }
        }
        self.filter_switcher();
    }
    /// One row up or down.
    fn go_switcher(&mut self, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let Some(here) = s.page.out.spots.get(self.st.selected).map(|s| s.r) else { return };
        let best = s.page.out.spots.iter().enumerate().filter(|(_, s)| (s.r.y - here.y) * dy > 1.0).min_by(|a, b| {
            let d = |r: &Rect| (r.y - here.y).abs() * 10.0 + (r.cx() - here.cx()).abs();
            d(&a.1.r).total_cmp(&d(&b.1.r))
        });
        if let Some((i, _)) = best {
            self.st.selected = i;
            self.dirty |= topic::VIEW;
        }
    }
    fn filter_switcher(&mut self) {
        let q = self.st.draft(Field::Filter).trim().to_string();
        let st = &self.st;
        let fits = |h: &isize| {
            let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) else { return false };
            let app = st.owner.get(h).map(|o| st.app_name(o)).unwrap_or_default();
            q.is_empty() || smooth_core::search::score(&q, &app).max(smooth_core::search::score(&q, &w.title)).is_some()
        };
        let v: Vec<isize> = self.switch_all.iter().filter(|h| fits(h)).copied().collect();
        self.st.switch = v;
        self.st.selected = 0;
        self.dirty |= topic::VIEW | topic::EDIT;
        if self.waiting(Tick::Switcher) {
            self.later(Tick::Switcher, 0);
        }
    }

    /// Put a panel that opened by itself under the user's control.
    fn keep_open(&mut self, h: isize) {
        self.soft = false;
        self.cancel(Tick::Unhover);
        if !self.run.hands_off {
            let front = wins::foreground();
            if !self.screens.iter().any(|s| s.input == front) {
                self.before = front;
            }
            win::focus(h);
        }
    }

    // Dragging from other programs.

    pub fn dragged(&mut self, h: isize, at: Option<(i32, i32)>) {
        let Some(n) = self.index(h) else { return };
        match at {
            Some((sx, sy)) => {
                self.last = (sx, sy);
                self.at_the_edge(n);
                let (x, y) = self.screens[n].desktop_point(sx, sy);
                let on_pill = matches!(self.screens[n].hit(&self.st, x, y), Some((Slot::Bar(Island::Pill), _)));
                if on_pill && self.shown.panel.is_none() && self.st.cfg.home.stash {
                    (self.st.tab, self.st.day) = (Tab::Stash, self.st.today());
                    (self.st.front, self.st.month) = (Front::Notes, false);
                    if let (m, Some(r)) = (self.screens[n].m.id, self.screens[n].island(Island::Pill)) {
                        self.open_soft(self.merged(What::Home, m), m, r);
                    }
                }
                self.cancel(Tick::Unhover);
            }
            None => self.after(Tick::Unhover, 350),
        }
    }
    pub fn dropped(&mut self, _h: isize, files: Vec<String>, text: Option<String>) {
        use smooth_core::stash::StashKind;
        if !files.is_empty() {
            self.keep(StashKind::Files(files));
        } else if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            self.keep(StashKind::Text(t));
        }
        self.after(Tick::Unhover, 1200);
    }
    /// Asked for by a screen reader.
    pub fn asked(&mut self, h: isize, id: usize, what: Ask) {
        let Some((slot, place)) = crate::uia::decode(id) else { return };
        let Some(n) = self.index(h) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        match (what, &s.act) {
            (Ask::Focus, _) => self.focus_on(n, slot, place),
            (Ask::Value(v), Act::Slide(x)) => {
                self.slide_to(x, v);
                self.slide_end(x);
            }
            (Ask::Text(t), Act::Field(f)) => {
                self.set_field(Some(*f));
                self.st.drafts.insert(*f, TextBox::new(&t));
                self.dirty |= topic::EDIT;
                self.edited(*f);
            }
            _ => self.act(s.act, At { monitor: self.screens[n].m.id, slot, from: r, x: r.x, y: r.bottom() }),
        }
    }

    /// Beside the pointer, far enough for its shadow not to change the colour being picked.
    pub fn cursor_tip(&mut self, text: String, x: i32, y: i32) {
        let id = util::monitor_at(x, y);
        let Some(s) = self.screens.iter().find(|s| s.m.id == id) else { return };
        let (ux, uy) = s.point(x - s.m.x, y - s.m.y);
        let side = if ux + 180.0 > s.ctx.w { -90.0 } else { 90.0 };
        self.shown.picker = Some(Panel { what: What::Tip(text), monitor: id, from: rect(ux + side - 20.0, uy + 10.0, 40.0, 20.0) });
        self.dirty |= topic::VIEW;
    }
}

fn first_tray<'a>(mut spots: impl Iterator<Item = (Place, &'a Act)>) -> Option<Place> {
    spots.find_map(|(p, a)| matches!(a, Act::Tray(_)).then_some(p))
}

/// What a key for a panel does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Open,
    Close,
    /// What is open is on another screen than the pointer.
    Move,
}
/// `open`: the panel that is open and its screen. `any`: the key closes every panel, not only its own.
fn answer(open: Option<(&What, isize)>, key: &What, here: isize, any: bool) -> Answer {
    match open {
        Some((w, _)) if !any && w != key => Answer::Open,
        Some((_, screen)) if screen == here => Answer::Close,
        Some(_) => Answer::Move,
        None => Answer::Open,
    }
}

fn pointer_moved(origin: &mut Option<(i32, i32)>, at: (i32, i32)) -> bool {
    match *origin {
        Some(start) if (at.0 - start.0).abs().max((at.1 - start.1).abs()) <= 4 => false,
        Some(_) => {
            *origin = None;
            true
        }
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_b_skips_controls_and_hidden_icons() {
        let controls = [(Place::Chrome(0), &Act::Wifi(true))];
        assert_eq!(first_tray(controls.into_iter()), None);
        let icons = [(Place::Chrome(1), &Act::Tray(3)), (Place::Chrome(2), &Act::Tray(6))];
        assert_eq!(first_tray(controls.into_iter().chain(icons)), Some(Place::Chrome(1)));
    }

    #[test]
    fn a_key_opens_its_panel_where_the_pointer_is() {
        let (start, home, clips) = (What::Start, What::Home, What::Clips);
        assert_eq!(answer(None, &start, 1, true), Answer::Open);
        assert_eq!(answer(Some((&start, 1)), &start, 1, true), Answer::Close);
        assert_eq!(answer(Some((&start, 1)), &start, 2, true), Answer::Move);
        // The Windows key closes whatever is open, but only on its own screen.
        assert_eq!(answer(Some((&home, 1)), &start, 1, true), Answer::Close);
        assert_eq!(answer(Some((&home, 1)), &start, 2, true), Answer::Move);
        assert_eq!(answer(Some((&start, 1)), &clips, 1, false), Answer::Open);
        assert_eq!(answer(Some((&clips, 1)), &clips, 2, false), Answer::Move);
    }

    #[test]
    fn switcher_ignores_still_cursor_until_it_moves() {
        let mut origin = Some((500, 300));
        assert!(!pointer_moved(&mut origin, (500, 300)));
        assert!(!pointer_moved(&mut origin, (504, 297)));
        assert_eq!(origin, Some((500, 300)));
        assert!(pointer_moved(&mut origin, (505, 300)));
        assert_eq!(origin, None);
        assert!(pointer_moved(&mut origin, (500, 300)));
    }
}
