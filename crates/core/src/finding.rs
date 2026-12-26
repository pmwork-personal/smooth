//! Finding files with the index of another program: what to ask Everything and Arke, and how to read what they say.
use serde_json::{json, Value};

/// What programs keep for themselves, and shortcuts to apps, which are found as apps.
const OF_NO_USE: [&str; 2] = [r"\AppData\", r"\Start Menu\"];
/// The same on whole disks, where Windows and those who write programs have millions of files.
const NOISE: [&str; 5] = [r"\$Recycle.Bin\", r"\node_modules\", r"\.git\", r":\Windows\", r":\ProgramData\"];

/// How many to ask for, so that enough are left of them.
pub const MANY: u32 = 80;

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub path: String,
    pub folder: bool,
}
impl Found {
    fn new(path: String, folder: bool) -> Option<Found> {
        let name = path.trim_end_matches('\\').rsplit('\\').next().filter(|n| !n.is_empty())?.to_string();
        Some(Found { name, path, folder })
    }
}

pub fn of_use(path: &str) -> bool {
    !OF_NO_USE.iter().any(|p| path.contains(p))
}
/// The best of them, in the order they came: first those whose name begins with what was typed.
pub fn best(found: Vec<Found>, query: &str, max: usize) -> Vec<Found> {
    let q = query.trim().to_lowercase();
    let quiet = |p: &str| {
        let p = p.to_lowercase();
        !OF_NO_USE.iter().chain(&NOISE).any(|n| p.contains(&n.to_lowercase()))
    };
    let (mut first, rest): (Vec<_>, Vec<_>) = found.into_iter().filter(|f| quiet(&f.path)).partition(|f| f.name.to_lowercase().starts_with(&q));
    first.extend(rest);
    first.truncate(max);
    first
}

/// The interface of Everything, a program by voidtools.
pub mod everything {
    use super::*;
    /// Its windows: version 1.4, and 1.5 while it is being tried out.
    pub const WINDOWS: [&str; 2] = ["EVERYTHING_TASKBAR_NOTIFICATION", "EVERYTHING_TASKBAR_NOTIFICATION_(1.5a)"];
    /// What marks a question.
    pub const MARK: usize = 18;
    /// What marks our answer. The number is ours to choose.
    pub const ANSWER: u32 = 0x534D_4F54;
    const NAME: u32 = 1;
    const PATH: u32 = 2;
    const NEWEST_FIRST: u32 = 14;

    /// `to`: the window the answer goes to.
    pub fn question(query: &str, to: u32) -> Vec<u8> {
        // What is of no use comes last: asked first, it is looked for in every path there is, which takes five times as long.
        let mut text = query.to_string();
        if query.matches('"').count() % 2 == 1 {
            text.push('"');
        }
        text.extend(OF_NO_USE.iter().chain(&NOISE).map(|n| format!(" !\"{n}\"")));
        let head = [to, ANSWER, 0, 0, MANY, NAME | PATH, NEWEST_FIRST];
        head.iter().flat_map(|v| v.to_le_bytes()).chain(text.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes())).collect()
    }
    /// `None` if this is no answer at all. An entry that cannot be read is left out.
    pub fn answer(b: &[u8]) -> Option<Vec<Found>> {
        let u32_at = |at: usize| Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?));
        // Length in letters, the letters, a zero.
        let text_at = |at: usize| {
            let n = (u32_at(at)? as usize).checked_mul(2)?;
            let from = at + 4;
            let s = b.get(from..from.checked_add(n)?)?;
            Some((String::from_utf16_lossy(&s.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()), from + n + 2))
        };
        let count = u32_at(4)? as usize;
        if u32_at(12)? != NAME | PATH {
            return None;
        }
        let entry = |i: usize| {
            let at = 20 + i * 8;
            let (flags, data) = (u32_at(at)?, u32_at(at + 4)? as usize);
            let (name, next) = text_at(data)?;
            let (dir, _) = text_at(next)?;
            // A disk is in no folder.
            let path = if dir.is_empty() { format!("{name}\\") } else { format!("{}\\{name}", dir.trim_end_matches('\\')) };
            Found::new(path, flags & 3 != 0)
        };
        Some((0..count.min(b.len() / 8)).filter_map(entry).collect())
    }
}

/// The search of Arke, by its public interface.
pub mod arke {
    use super::*;
    pub fn question(query: &str) -> String {
        json!({ "v": 1, "cmd": "search", "query": query, "limit": MANY }).to_string()
    }
    /// `None` if it does not search, for whatever reason.
    pub fn answer(b: &[u8]) -> Option<Vec<Found>> {
        let v: Value = serde_json::from_slice(b).ok()?;
        if v["v"] != 1 {
            return None;
        }
        Some(v["hits"].as_array()?.iter().filter_map(|h| Found::new(h["path"].as_str()?.to_string(), h["is_dir"] == true)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn found(paths: &[&str]) -> Vec<Found> {
        paths.iter().filter_map(|p| Found::new(p.to_string(), false)).collect()
    }
    #[test]
    fn a_name_that_begins_like_that_comes_first() {
        let v = found(&[r"C:\a\my notes.txt", r"D:\x\Notes.md", r"C:\Users\a\AppData\Local\notes", r"D:\p\node_modules\notes.js", r"C:\windows\notes.dll", r"D:\Windows notes\notes 2"]);
        let names = |max| best(v.clone(), " NOTES", max).into_iter().map(|f| f.name).collect::<Vec<_>>();
        assert_eq!(names(8), ["Notes.md", "notes 2", "my notes.txt"]);
        assert_eq!(names(1), ["Notes.md"]);
    }
    /// An answer as Everything sends it.
    fn said(items: &[(u32, &str, &str)]) -> Vec<u8> {
        let (mut head, mut data) = (vec![items.len() as u32 + 100, items.len() as u32, 0, 3, 14], vec![]);
        for (flags, name, dir) in items {
            head.extend([*flags, (20 + items.len() * 8 + data.len()) as u32]);
            for t in [name, dir] {
                data.extend((t.encode_utf16().count() as u32).to_le_bytes());
                data.extend(t.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()));
            }
        }
        head.iter().flat_map(|v| v.to_le_bytes()).chain(data).collect()
    }
    #[test]
    fn everything_is_understood() {
        let b = said(&[(0, "żółw 🐢.png", r"D:\Zdjęcia"), (1, "a", r"C:\"), (3, "C:", "")]);
        let v = everything::answer(&b).unwrap();
        assert_eq!(v.iter().map(|f| (f.name.as_str(), f.path.as_str(), f.folder)).collect::<Vec<_>>(), [("żółw 🐢.png", r"D:\Zdjęcia\żółw 🐢.png", false), ("a", r"C:\a", true), ("C:", r"C:\", true)]);
        assert_eq!(everything::answer(&said(&[])), Some(vec![]));
    }
    #[test]
    fn a_broken_answer_does_no_harm() {
        let b = said(&[(0, "one", r"C:\x"), (1, "two", r"C:\y")]);
        for n in 0..b.len() {
            let _ = everything::answer(&b[..n]);
        }
        for at in 0..b.len() {
            for v in [0, 0x7f, 0xff] {
                let mut b = b.clone();
                b[at] = v;
                let _ = everything::answer(&b);
            }
        }
        assert_eq!(everything::answer(&[]), None);
        assert_eq!(everything::answer(&[0xff; 64]), None);
    }
    #[test]
    fn a_question_to_everything() {
        let b = everything::question("a \"b", 7);
        assert_eq!((&b[..4], &b[16..20]), (&7u32.to_le_bytes()[..], &MANY.to_le_bytes()[..]));
        let text = String::from_utf16(&b[28..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()).unwrap();
        assert!(text.starts_with("a \"b\" !\"\\AppData\\\" ") && text.ends_with("\"\0"));
    }
    #[test]
    fn arke_is_understood() {
        let v = arke::answer(br#"{"v":1,"hits":[{"path":"C:\\docs\\r.pdf","is_dir":false,"size":1},{"path":"C:\\docs","is_dir":true,"size":null},{"size":2}],"more":true,"total":9}"#).unwrap();
        assert_eq!(v.iter().map(|f| (f.name.as_str(), f.folder)).collect::<Vec<_>>(), [("r.pdf", false), ("docs", true)]);
        assert_eq!(arke::answer(br#"{"v":1,"hits":[],"more":false,"total":0}"#), Some(vec![]));
        for no in [r#"{"v":1,"error":{"code":"unavailable","message":""}}"#, r#"{"v":2,"hits":[]}"#, "", "[]"] {
            assert_eq!(arke::answer(no.as_bytes()), None, "{no}");
        }
        let q: Value = serde_json::from_str(&arke::question("a \"b\\")).unwrap();
        assert_eq!((q["cmd"].as_str(), q["query"].as_str()), (Some("search"), Some("a \"b\\")));
    }
}
