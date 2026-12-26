//! Finding files through an index somebody else keeps: Everything, Arke or Windows. Nothing is indexed here.
use crate::ask;
use smooth_core::finding::{self, arke, everything};
use std::time::Duration;
use windows::core::*;
use windows::Storage::Search::*;
use windows::Storage::*;

pub use smooth_core::finding::Found as Hit;

/// Longer than this nobody waits for the other two, and Windows is asked.
const PATIENCE: Duration = Duration::from_millis(1500);

/// With Everything. `None` if it is not there.
pub fn everything(query: &str, max: usize) -> Option<Vec<Hit>> {
    let h = everything::WINDOWS.iter().find_map(|w| ask::window(w))?;
    // Handles of windows fit into 32 bits, also in programs of 64.
    let b = ask::message(h, everything::MARK, everything::ANSWER as usize, PATIENCE, |me| everything::question(query, me.0 as usize as u32))?;
    Some(finding::best(everything::answer(&b)?, query, max))
}
/// With Arke. `None` if it is not running, or does not search the whole computer.
pub fn arke(query: &str, max: usize) -> Option<Vec<Hit>> {
    let b = ask::program(&crate::folders::program()?, &["--api", &arke::question(query)], PATIENCE)?;
    Some(finding::best(arke::answer(&b)?, query, max))
}

/// Files and folders under the user's profile whose name contains every word of `query`.
pub fn search(query: &str, max: usize) -> Result<Vec<Hit>> {
    let Some((home, names)) = home().zip(names(query)) else { return Ok(vec![]) };
    find(&home, &names, max)
}
/// The same everywhere else, for those who let Windows index more than their own folders. A disk it does not index has
/// nothing to say, and says so at once.
pub fn elsewhere(query: &str, max: usize) -> Vec<Hit> {
    let Some((home, names)) = home().zip(names(query)) else { return vec![] };
    let filter = format!("{names} AND NOT System.ItemPathDisplay:~<\"{home}\\\"");
    let mut out = vec![];
    for disk in crate::stats::fixed() {
        if out.len() < max {
            out.extend(find(&format!("{disk}:\\"), &filter, max - out.len()).unwrap_or_default());
        }
    }
    out
}

fn home() -> Option<String> {
    std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty())
}
/// The question to the index: every word somewhere in the name.
fn names(query: &str) -> Option<String> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':'], "")).filter(|w| !w.is_empty()).collect();
    (!words.is_empty()).then(|| words.iter().map(|w| format!("System.FileName:~=\"{w}\"")).collect::<Vec<_>>().join(" AND "))
}
fn find(dir: &str, filter: &str, max: usize) -> Result<Vec<Hit>> {
    let o = QueryOptions::new()?;
    o.SetFolderDepth(FolderDepth::Deep)?;
    o.SetIndexerOption(IndexerOption::OnlyUseIndexer)?;
    o.SetUserSearchFilter(&HSTRING::from(filter))?;
    let sort = o.SortOrder()?;
    sort.Clear()?;
    sort.Append(&SortEntry { PropertyName: h!("System.DateModified").clone(), AscendingOrder: false })?;
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir))?.join()?;
    let items = dir.CreateItemQueryWithOptions(&o)?.GetItemsAsync(0, max as u32)?.join()?;
    Ok(items
        .into_iter()
        .filter_map(|i| Some(Hit { name: i.Name().ok()?.to_string(), path: i.Path().ok()?.to_string(), folder: i.IsOfType(StorageItemTypes::Folder).unwrap_or(false) }))
        .filter(|h| !h.path.is_empty() && finding::of_use(&h.path))
        .collect())
}
