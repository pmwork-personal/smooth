//! Who shows folders: what to say to Arke, and how to know its traces in the settings of Windows.
//!
//! Arke (<https://github.com/Koimsurai/Arke>) is a file manager of its own. What is used here is its public interface, version 1.
use serde_json::{json, Value};

/// The class of its windows.
pub const WINDOW: &str = "ArkeWindow";
/// What marks a message of this interface.
pub const MARK: usize = 0x454B_5241;
/// It comes in two versions: our own one, called Lens, and the official one. Ours goes first where both are there.
pub struct Edition {
    pub exe: &'static str,
    /// Its folder in the settings of the account.
    pub data: &'static str,
    /// What the verbs of Windows name when they call it directly.
    pub class: &'static str,
    /// The entry of its installer in the list of apps.
    pub entry: &'static str,
}
pub const EDITIONS: [Edition; 2] = [
    Edition { exe: "lens.exe", data: "Smooth Lens", class: "{81363545-2FB7-4108-BBFF-5D9FBBCBA01A}", entry: "{366393E5-9F7D-4DD6-B006-590500C44CC0}_is1" },
    Edition { exe: "arke.exe", data: "Arke", class: "{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}", entry: "{3593FF9D-559F-4CAF-98F5-21A310C846D4}_is1" },
];
impl Edition {
    /// Which one this program is, by the name of its file.
    pub fn of(exe: &str) -> Option<&'static Edition> {
        let name = exe.rsplit('\\').next()?.to_lowercase();
        EDITIONS.iter().find(|e| name == e.exe || name.ends_with(".exe") && name.starts_with(&e.exe.replace(".exe", "-")))
    }
}
/// What the windows of ours go by in the bar.
pub const LENS: &str = "SmoothGlass.Lens";

/// Show a folder, with something in it selected. In a tab of its own, so that no other folder goes away for it.
pub fn request(folder: &str, select: Option<&str>) -> String {
    let mut v = json!({ "v": 1, "cmd": "open", "path": folder, "new_tab": true });
    if let Some(name) = select {
        v["select"] = json!([name]);
    }
    v.to_string()
}
pub fn accepted(reply: &[u8]) -> bool {
    serde_json::from_slice::<Value>(reply).is_ok_and(|v| v["v"] == 1 && v["ok"] == true)
}

/// The folder something is in, and its name there. A drive or a share is in none.
pub fn place(path: &str) -> (String, Option<String>) {
    let p = path.trim_end_matches('\\');
    let whole = || (path.to_string(), None);
    let Some(i) = p.rfind('\\') else { return whole() };
    let (folder, name) = (&p[..i], &p[i + 1..]);
    if let Some(share) = folder.strip_prefix(r"\\") {
        if !share.contains('\\') {
            return whole();
        }
    }
    if name.is_empty() || folder.is_empty() || folder == "\\" {
        return whole();
    }
    // `C:` alone would be wherever that drive was left.
    (if folder.ends_with(':') { format!("{folder}\\") } else { folder.to_string() }, Some(name.to_string()))
}

/// The program, if this is one of the commands Arke puts in the settings of Windows. What anybody else wrote there is not ours to judge.
pub fn program(command: &str) -> Option<&str> {
    let (exe, rest) = command.trim().strip_prefix('"')?.split_once('"')?;
    let known = matches!(rest.trim(), r#""%1""# | r#"--new-window "%1""# | "--home");
    (known && Edition::of(exe).is_some() && exe.contains(":\\")).then_some(exe)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_request_survives_any_path() {
        for (folder, name) in [(r"C:\", None), (r"D:\Zdjęcia \ 'a' & b", Some("żółw \"1\".png")), (r"\\nas\share\x", Some("a"))] {
            let v: Value = serde_json::from_str(&request(folder, name)).unwrap();
            assert_eq!((v["v"].as_i64(), v["cmd"].as_str(), v["path"].as_str()), (Some(1), Some("open"), Some(folder)));
            assert_eq!(v["select"].get(0).and_then(|s| s.as_str()), name);
        }
        assert!(!request(r"C:\", None).contains("select"));
    }
    #[test]
    fn only_a_clear_yes_counts() {
        assert!(accepted(br#"{"v":1,"ok":true,"later":"more"}"#));
        for no in [r#"{"v":1,"error":{"code":"not_found","message":"x"}}"#, r#"{"v":2,"ok":true}"#, r#"{"v":1,"ok":false}"#, "", "ok", "[]", "null"] {
            assert!(!accepted(no.as_bytes()), "{no}");
        }
    }
    #[test]
    fn everything_is_somewhere() {
        let at = |p: &str| {
            let (f, n) = place(p);
            format!("{f}|{}", n.unwrap_or_default())
        };
        assert_eq!(at(r"C:\a\b.txt"), r"C:\a|b.txt");
        assert_eq!(at(r"C:\a\b\"), r"C:\a|b");
        assert_eq!(at(r"C:\b.txt"), r"C:\|b.txt");
        assert_eq!(at(r"C:\"), r"C:\|");
        assert_eq!(at(r"\\nas\share\b.txt"), r"\\nas\share|b.txt");
        assert_eq!(at(r"\\nas\share"), r"\\nas\share|");
        assert_eq!(at(r"\\nas"), r"\\nas|");
        assert_eq!(at("name"), "name|");
    }
    #[test]
    fn others_are_not_taken_for_arke() {
        let exe = r"C:\Program Files\Arke\arke.exe";
        for args in [r#""%1""#, r#"--new-window "%1""#, "--home"] {
            assert_eq!(program(&format!("\"{exe}\" {args}")), Some(exe));
        }
        assert_eq!(program(r#""D:\x\Arke-0.15.0.exe" "%1""#), Some(r"D:\x\Arke-0.15.0.exe"));
        assert_eq!(program(r#""C:\Programs\Smooth Lens\lens.exe" --new-window "%1""#), Some(r"C:\Programs\Smooth Lens\lens.exe"));
        assert_eq!(program(r#""C:\a\lenses.exe" "%1""#), None);
        for other in
            [r#""C:\Files\files.exe" "%1""#, r#""C:\Arke\other.exe" "%1""#, r#""C:\a\arke.exe" --delete "%1""#, r#"C:\a\arke.exe "%1""#, r#""arke.exe" "%1""#, "", "\"", "%SystemRoot%\\Explorer.exe"]
        {
            assert_eq!(program(other), None, "{other}");
        }
    }
}
