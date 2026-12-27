//! Folders among the apps on the bar. An app in one stays pinned, and keeps its place in the order; the folder stands where the first
//! of its apps would.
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
    let mut out: Vec<Cell> = vec![];
    for t in tasks {
        let Some(f) = start::home(folders, &t.id) else {
            out.push(Cell::App(t));
            continue;
        };
        match out.iter_mut().find(|c| c.id() == f.id) {
            Some(Cell::Folder(_, v)) => v.push(t),
            _ => out.push(Cell::Folder(f.id.clone(), vec![t])),
        }
    }
    out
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
        assert_eq!(look(&cells(tasks(&["c", "d"]), &f)), ["c:c", "folder:1:d"]);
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
