//! Folders among the apps on the bar. An app in one stays pinned, and keeps its place in the order; the folder stands where the first
//! of its apps would. An app that runs steps out and stands next to it for as long as it does. A folder with one app left is not
//! worth a click: then that one stands there itself.
use crate::start::{self, Folder};
use crate::tasks::Task;

/// One place on the bar.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    App(Task),
    /// Its id, and the apps in it that are there.
    Folder(String, Vec<Task>),
}
impl Cell {
    pub fn id(&self) -> &str {
        match self {
            Cell::App(t) => &t.id,
            Cell::Folder(id, _) => id,
        }
    }
    pub fn tasks(&self) -> &[Task] {
        match self {
            Cell::App(t) => std::slice::from_ref(t),
            Cell::Folder(_, v) => v,
        }
    }
}

pub fn cells(tasks: Vec<Task>, folders: &[Folder]) -> Vec<Cell> {
    let mut units: Vec<(Option<&str>, Vec<Task>)> = vec![];
    for t in tasks {
        let home = start::home(folders, &t.id).map(|f| f.id.as_str());
        match units.iter_mut().find(|u| home.is_some() && u.0 == home) {
            Some(u) => u.1.push(t),
            None => units.push((home, vec![t])),
        }
    }
    let mut out = vec![];
    for (home, tasks) in units {
        match home.filter(|_| tasks.iter().filter(|t| t.windows.is_empty()).count() > 1) {
            Some(id) => {
                let (rest, run): (Vec<_>, Vec<_>) = tasks.into_iter().partition(|t| t.windows.is_empty());
                out.push(Cell::Folder(id.into(), rest));
                out.extend(run.into_iter().map(Cell::App));
            }
            None => out.extend(tasks.into_iter().map(Cell::App)),
        }
    }
    out
}
/// A row for which there may be too little room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Split {
    pub bar: Vec<Cell>,
    /// What is behind the button for more.
    pub rest: Vec<Cell>,
}
/// Room for `n` cells on the bar: whatever runs comes first, then the others as they are arranged. All of them keep their order. If more
/// runs than there is room for, those stay that were used last. `used` are the windows by when they were, the last one first.
pub fn split(tasks: Vec<Task>, folders: &[Folder], n: usize, used: &[isize]) -> Split {
    let place: Vec<String> = tasks.iter().map(|t| t.id.clone()).collect();
    let row = cells(tasks, folders);
    if row.len() <= n {
        return Split { bar: row, rest: vec![] };
    }
    let rank = |c: &Cell| {
        let last = c.tasks().iter().flat_map(|t| &t.windows).map(|w| used.iter().position(|u| u == w).unwrap_or(used.len())).min();
        // A folder may stand next to one that has left it, further up the row than it is itself.
        (last.is_none(), last.unwrap_or(0), place.iter().position(|p| c.tasks().first().is_some_and(|t| t.id == *p)))
    };
    let mut best: Vec<usize> = (0..row.len()).collect();
    best.sort_by_key(|i| rank(&row[*i]));
    best.truncate(n);
    let mut out = Split::default();
    for (i, c) in row.into_iter().enumerate() {
        if best.contains(&i) { &mut out.bar } else { &mut out.rest }.push(c);
    }
    out
}
impl Split {
    pub fn all(&self) -> impl Iterator<Item = &Cell> {
        self.bar.iter().chain(&self.rest)
    }
    /// All apps with those on the bar in this order. The others come after them, or another one would take the place of what was moved.
    pub fn with_bar(&self, bar: Vec<String>) -> Vec<String> {
        bar.into_iter().chain(ids(&self.rest)).collect()
    }
    /// All apps after moving `what`, one of the rest, next to another one of those.
    pub fn moved(&self, what: &str, on: &str, after: bool) -> Option<Vec<String>> {
        let mut rest = self.rest.clone();
        let c = rest.remove(rest.iter().position(|c| c.id() == what)?);
        rest.insert(rest.iter().position(|c| c.id() == on)? + after as usize, c);
        Some(ids(&self.bar).chain(ids(&rest)).collect())
    }
    /// All apps after `what`, one of the rest, has gone to the bar, as the cell `at` there. The last one that does not run makes room for
    /// it. If all of them run, or `what` does, there is none to be had.
    pub fn onto_bar(&self, what: &str, at: usize) -> Option<Vec<String>> {
        let idle = |c: &Cell| c.tasks().iter().all(|t| t.windows.is_empty());
        let c = self.rest.iter().find(|c| c.id() == what && idle(c))?;
        let out = self.bar.iter().rposition(idle)?;
        let mut bar: Vec<&Cell> = self.bar.iter().collect();
        let gone = bar.remove(out);
        bar.insert((at - (at > out) as usize).min(bar.len()), c);
        let rest = std::iter::once(gone).chain(self.rest.iter().filter(|c| c.id() != what));
        Some(bar.into_iter().chain(rest).flat_map(|c| c.tasks()).map(|t| t.id.clone()).collect())
    }
}
fn ids(cells: &[Cell]) -> impl Iterator<Item = String> + '_ {
    cells.iter().flat_map(|c| c.tasks()).map(|t| t.id.clone())
}
/// The folder each cell belongs to, if that has more than one here.
fn kin<'a>(cells: &'a [Cell], folders: &'a [Folder]) -> Vec<Option<&'a str>> {
    let of = |c: &'a Cell| match c {
        Cell::App(t) => start::home(folders, &t.id).map(|f| f.id.as_str()),
        Cell::Folder(id, _) => Some(id.as_str()),
    };
    let all: Vec<_> = cells.iter().map(of).collect();
    all.iter().map(|k| k.filter(|_| all.iter().filter(|o| *o == k).count() > 1)).collect()
}
/// Before which cells there is a line: around those that belong to one folder and do not all lie in it.
pub fn lines(cells: &[Cell], folders: &[Folder]) -> Vec<bool> {
    let k = kin(cells, folders);
    (0..k.len()).map(|i| i > 0 && k[i] != k[i - 1]).collect()
}
/// What the cell `from` does when it is dragged to `x`, given the middle of each and how wide one is.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    Stay,
    /// It lies on this cell.
    On(usize),
    /// All apps in their new order.
    Order(Vec<String>),
}
/// Whatever belongs to one folder moves together, and only among itself one by one.
pub fn drag(cells: &[Cell], folders: &[Folder], centres: &[f32], from: usize, x: f32, slot: f32) -> Drag {
    let n = cells.len().min(centres.len());
    if from >= n {
        return Drag::Stay;
    }
    let k = &kin(cells, folders)[..n];
    let own = |i: usize| k[from].is_some() && k[i] == k[from];
    let folder = |i: usize| matches!(cells[i], Cell::Folder(..));
    if !folder(from) {
        if let Some(i) = (0..n).find(|i| *i != from && !own(*i) && (x - centres[*i]).abs() <= slot * 0.36) {
            return Drag::On(i);
        }
    }
    let ids = |order: &[usize]| Drag::Order(order.iter().flat_map(|i| cells[*i].tasks()).map(|t| t.id.clone()).collect());
    let mut all: Vec<usize> = (0..cells.len()).collect();
    let kin: Vec<usize> = (0..n).filter(|i| own(*i)).collect();
    if let (Some(first), Some(last)) = (kin.first(), kin.last()) {
        if x > centres[*first] - slot / 2.0 && x < centres[*last] + slot / 2.0 {
            // The folder itself stays in front of those that have left it.
            let some: Vec<usize> = kin.iter().copied().filter(|i| !folder(*i)).collect();
            let Some(at) = some.iter().position(|i| *i == from) else { return Drag::Stay };
            let to = crate::layout::drop_index(&some.iter().map(|i| centres[*i]).collect::<Vec<_>>(), at, x);
            if to == at {
                return Drag::Stay;
            }
            crate::layout::move_item(&mut all, from, some[to]);
            return ids(&all);
        }
    }
    let mut units: Vec<Vec<usize>> = vec![];
    for i in 0..n {
        match units.last_mut().filter(|u| k[i].is_some() && k[u[0]] == k[i]) {
            Some(u) => u.push(i),
            None => units.push(vec![i]),
        }
    }
    let middles: Vec<f32> = units.iter().map(|u| (centres[u[0]] + centres[u[u.len() - 1]]) / 2.0).collect();
    let Some(at) = units.iter().position(|u| u.contains(&from)) else { return Drag::Stay };
    let to = crate::layout::drop_index(&middles, at, x);
    if to == at {
        return Drag::Stay;
    }
    crate::layout::move_item(&mut units, at, to);
    ids(&units.concat().into_iter().chain(n..cells.len()).collect::<Vec<_>>())
}

/// A folder is for two or more, and nothing is in two of them.
pub fn tidy(folders: &mut Vec<Folder>) {
    let (mut ids, mut apps) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    folders.retain_mut(|f| {
        if !start::is_folder(&f.id) || !ids.insert(f.id.clone()) {
            return false;
        }
        f.apps.retain(|a| !start::is_folder(a) && apps.insert(a.clone()));
        f.apps.len() > 1
    });
}
/// `what` was let go over `on`: into that folder, or both into a new one. Folders do not go into each other.
pub fn join(folders: &mut Vec<Folder>, what: &str, on: &str) -> bool {
    if what == on || start::is_folder(what) || start::home(folders, on).is_some() {
        return false;
    }
    if start::is_folder(on) && start::folder(folders, on).is_none_or(|f| f.apps.iter().any(|a| a == what)) {
        return false;
    }
    folders.iter_mut().for_each(|f| f.apps.retain(|a| a != what));
    match folders.iter_mut().find(|f| f.id == on) {
        Some(f) => f.apps.push(what.into()),
        None => folders.push(Folder { id: start::free(folders), name: String::new(), apps: vec![on.into(), what.into()] }),
    }
    tidy(folders);
    true
}
pub fn leave(folders: &mut Vec<Folder>, app: &str) {
    folders.iter_mut().for_each(|f| f.apps.retain(|a| a != app));
    tidy(folders);
}
/// Bring some of the apps into this order. The places they have between them stay theirs, so everything else stays where it is.
pub fn reorder(order: &mut [String], now: &[String]) {
    let mut next = now.iter().filter(|a| order.contains(a)).cloned().collect::<Vec<_>>().into_iter();
    for o in order.iter_mut().filter(|o| now.contains(o)) {
        if let Some(n) = next.next() {
            *o = n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tasks(ids: &[&str]) -> Vec<Task> {
        ids.iter().map(|i| Task { id: i.to_string(), windows: vec![], pinned: true }).collect()
    }
    fn look(c: &[Cell]) -> Vec<String> {
        c.iter().map(|c| format!("{}:{}", c.id(), c.tasks().iter().map(|t| t.id.as_str()).collect::<String>())).collect()
    }
    #[test]
    fn a_folder_stands_where_its_first_app_does() {
        let mut f = vec![];
        assert!(join(&mut f, "d", "b"));
        assert_eq!(look(&cells(tasks(&["a", "b", "c", "d", "e"]), &f)), ["a:a", "folder:1:bd", "c:c", "e:e"]);
        assert!(join(&mut f, "a", "folder:1"));
        assert_eq!(look(&cells(tasks(&["a", "b", "c", "d", "e"]), &f)), ["folder:1:abd", "c:c", "e:e"]);
        assert!(!join(&mut f, "a", "folder:1") && !join(&mut f, "folder:1", "c") && !join(&mut f, "c", "c") && !join(&mut f, "c", "folder:9"));
        // On a screen that shows only its own, there may be less in it.
        assert_eq!(look(&cells(tasks(&["c", "d"]), &f)), ["c:c", "d:d"]);
    }
    fn running(ids: &[&str], run: &str) -> Vec<Task> {
        tasks(ids).into_iter().map(|t| Task { windows: if run.contains(&t.id) { vec![1] } else { vec![] }, ..t }).collect()
    }
    #[test]
    fn what_runs_steps_out_of_its_folder() {
        let f = [Folder { id: "folder:1".into(), name: String::new(), apps: ["b", "c", "d"].map(String::from).into() }];
        let row = |run| cells(running(&["a", "b", "c", "d", "e"], run), &f);
        let cut = |run| lines(&row(run), &f).iter().map(|l| if *l { '|' } else { '.' }).collect::<String>();
        assert_eq!((look(&row("")), cut("")), (["a:a", "folder:1:bcd", "e:e"].map(String::from).into(), "...".into()));
        // It stands next to the folder, between lines.
        assert_eq!((look(&row("ac")), cut("ac")), (["a:a", "folder:1:bd", "c:c", "e:e"].map(String::from).into(), ".|.|".into()));
        // One left: there is no folder any more, but the lines stay.
        assert_eq!((look(&row("bc")), cut("bc")), (["a:a", "b:b", "c:c", "d:d", "e:e"].map(String::from).into(), ".|..|".into()));
        assert_eq!(look(&row("bcd")).len(), 5);
        // Nothing beside them, nothing to keep apart.
        assert_eq!(lines(&cells(running(&["b", "c", "d"], "b"), &f), &f), [false, false]);
    }
    #[test]
    fn what_runs_stays_on_the_bar() {
        let look = |s: &Split| (s.bar.iter().map(Cell::id).collect::<Vec<_>>().join(" "), s.rest.iter().map(Cell::id).collect::<Vec<_>>().join(" "));
        let of = |a: &str, b: &str| (a.to_string(), b.to_string());
        let all = ["a", "b", "c", "d", "e", "f"];
        let cut = |run, n| look(&split(running(&all, run), &[], n, &[]));
        assert_eq!(cut("", 6), of("a b c d e f", ""));
        assert_eq!(cut("", 4), of("a b c d", "e f"));
        assert_eq!(cut("ef", 4), of("a b e f", "c d"));
        assert_eq!(cut("e", 1), of("e", "a b c d f"));
        // More of them than there is room for: the ones used last, in the order of the row.
        let many: Vec<Task> = all.iter().zip(1..).map(|(a, w)| Task { id: a.to_string(), windows: vec![w], pinned: false }).collect();
        assert_eq!(look(&split(many.clone(), &[], 3, &[5, 2, 6, 1])), of("b e f", "a c d"));
        // Going back to one that is there changes nothing.
        assert_eq!(look(&split(many, &[], 3, &[6, 5, 2, 1])), of("b e f", "a c d"));
        // A folder does not run. It goes away as one, and what has left it stays.
        let f = [Folder { id: "folder:1".into(), name: String::new(), apps: ["b", "c", "d"].map(String::from).into() }];
        assert_eq!(look(&split(running(&all, "cf"), &f, 3, &[])), of("a c f", "folder:1 e"));
        assert_eq!(look(&split(tasks(&["c", "a", "b", "d"]).into_iter().map(|t| Task { windows: vec![1; (t.id == "c") as usize], ..t }).collect(), &f, 2, &[])), of("c a", "folder:1"));
    }
    #[test]
    fn what_is_moved_stays_where_it_is_put() {
        let all = ["a", "b", "c", "d", "e", "f"];
        let row = |order: &[String], run: &str| split(running(&order.iter().map(String::as_str).collect::<Vec<_>>(), run), &[], 4, &[]);
        let ids = |v: &[Cell]| v.iter().map(Cell::id).collect::<String>();
        let s = row(&all.map(String::from), "ef");
        assert_eq!((ids(&s.bar), ids(&s.rest)), ("abef".into(), "cd".into()));
        // To the end of the bar, past one that runs.
        let now = row(&s.with_bar(["b", "e", "f", "a"].map(String::from).into()), "ef");
        assert_eq!((ids(&now.bar), ids(&now.rest)), ("befa".into(), "cd".into()));
        // Among the rest.
        assert_eq!(ids(&row(&s.moved("d", "c", false).unwrap(), "ef").rest), "dc");
        assert_eq!(ids(&row(&s.moved("c", "d", true).unwrap(), "ef").rest), "dc");
        assert_eq!((s.moved("a", "c", true), s.moved("c", "a", true)), (None, None));
        // From there to the bar, wherever it is held.
        for (at, want) in [(0, "daef"), (1, "adef"), (2, "adef"), (3, "aedf"), (4, "aefd"), (9, "aefd")] {
            let now = row(&s.onto_bar("d", at).unwrap(), "ef");
            assert_eq!((ids(&now.bar), ids(&now.rest)), (want.into(), "bc".into()), "at {at}");
        }
        // Nobody there who could go.
        assert_eq!(row(&all.map(String::from), "abcd").onto_bar("e", 0), None);
        assert_eq!(row(&all.map(String::from), "abcde").onto_bar("e", 0), None);
    }
    #[test]
    fn a_family_moves_together() {
        let f = [Folder { id: "folder:1".into(), name: String::new(), apps: ["b", "c", "d"].map(String::from).into() }];
        let go = |run, from: usize, x: f32| {
            let row = cells(running(&["a", "b", "c", "d", "e"], run), &f);
            let centres: Vec<f32> = (0..row.len()).map(|i| i as f32 * 40.0).collect();
            match drag(&row, &f, &centres, from, x, 40.0) {
                Drag::Order(o) => o.concat(),
                Drag::On(i) => format!("on {}", row[i].id()),
                Drag::Stay => "-".into(),
            }
        };
        // a [bd] c e: past all of the family, or onto one of it.
        assert_eq!((go("c", 0, 41.0), go("c", 0, 62.0), go("c", 0, 100.0)), ("on folder:1".into(), "bdcae".into(), "bdcae".into()));
        // Whoever left the folder takes it along.
        assert_eq!((go("c", 2, 80.0), go("c", 2, 121.0), go("c", 2, 140.0), go("c", 2, -20.0)), ("-".into(), "on e".into(), "aebdc".into(), "bdcae".into()));
        // a b c d e, with b and c running: among themselves they change places.
        assert_eq!((go("bc", 1, 81.0), go("bc", 3, 45.0)), ("acbde".into(), "abdce".into()));
        assert_eq!(go("", 9, 0.0), "-");
    }
    #[test]
    fn a_folder_goes_with_the_last_but_one() {
        let mut f = vec![];
        join(&mut f, "b", "a");
        join(&mut f, "d", "c");
        assert_eq!(f.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["folder:1", "folder:2"]);
        join(&mut f, "b", "folder:2");
        assert_eq!((f.len(), f[0].apps.join("")), (1, "cdb".into()));
        leave(&mut f, "c");
        leave(&mut f, "d");
        assert!(f.is_empty());
    }
    #[test]
    fn others_keep_their_places() {
        let mut o: Vec<String> = ["a", "hidden", "b", "c", "x"].map(String::from).into();
        reorder(&mut o, &["c", "a", "b"].map(String::from));
        assert_eq!(o, ["c", "hidden", "a", "b", "x"]);
    }
}
