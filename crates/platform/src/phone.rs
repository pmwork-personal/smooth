//! The card Phone Link writes for the Start of Windows. It is only read, and only when it is about to be shown.
use std::io::Read;
use std::path::PathBuf;

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Packages\Microsoft.YourPhone_8wekyb3d8bbwe\LocalState\StartMenu\StartMenuCompanion.json"))
}
/// Pictures are in it too, but this is far more than they take.
const LIMIT: u64 = 8 << 20;
pub fn card() -> Option<String> {
    let mut s = String::new();
    std::fs::File::open(file()?).ok()?.take(LIMIT).read_to_string(&mut s).ok()?;
    Some(s)
}
