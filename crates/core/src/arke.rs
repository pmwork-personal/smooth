//! Lens, our own version of the file manager Arke: which installer is the newest one, and whether it is signed. And the accent colour of either.
//!
//! It keeps its own settings, updates itself, and is removed like any other program.
use serde_json::Value;

const REPO: &str = "pmwork-personal/smooth-lens";
/// What GitHub says about its newest release.
pub const NEWEST: &str = "https://api.github.com/repos/pmwork-personal/smooth-lens/releases/latest";
/// The key its releases are signed with, as it is built into Lens itself. Empty as long as there is none: then nothing is fetched.
pub const KEY: &str = "";
/// Its installer has no reason to be bigger than this.
pub const LARGEST: u64 = 96 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub version: String,
    /// The name of the file, which is signed as well.
    pub file: String,
    pub url: String,
    pub signature: String,
    pub size: u64,
}

/// The installer in that answer. `None` if there is none, or if anything would come from somewhere else.
pub fn newest(json: &str) -> Option<Setup> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    if ["draft", "prerelease"].iter().any(|k| v.get(k).and_then(Value::as_bool).unwrap_or(false)) {
        return None;
    }
    let version = text(&v, "tag_name").strip_prefix('v')?.to_string();
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let assets = v.get("assets")?.as_array()?;
    let find = |name: &str| {
        let a = assets.iter().find(|a| text(a, "name") == name)?;
        let url = text(a, "browser_download_url");
        url.starts_with(&format!("https://github.com/{REPO}/releases/download/")).then_some((url, a.get("size")?.as_u64()?))
    };
    let file = format!("lens-{version}-setup.exe");
    let (url, size) = find(&file)?;
    let (signature, _) = find(&format!("{file}.minisig"))?;
    (1..=LARGEST).contains(&size).then_some(Setup { version, file, url, signature, size })
}

/// The signed words beside a signature name the file and the version. Otherwise an older one that was signed once could be handed out.
pub fn meant(comment: &str, setup: &Setup) -> bool {
    let word = |k: &str| comment.split_whitespace().find_map(|w| w.strip_prefix(k));
    word("file:").is_some_and(|f| f.eq_ignore_ascii_case(&setup.file)) && word("version:") == Some(&setup.version)
}

/// Its settings with this accent colour, and the one there was. `None` if they cannot be read or have it already.
pub fn with_accent(settings: &str, accent: &str) -> Option<(String, String)> {
    let mut v: Value = serde_json::from_str(settings).ok()?;
    let all = v.as_object_mut()?;
    // Without one it is the orange of Arke.
    let was = match all.get("accent") {
        None => "arke".to_string(),
        Some(a) => a.as_str()?.to_string(),
    };
    if was.eq_ignore_ascii_case(accent) {
        return None;
    }
    all.insert("accent".into(), accent.into());
    Some((serde_json::to_string_pretty(&v).ok()?, was))
}

/// Which of the materials of Windows its windows have behind them, as Windows counts them, and whether it is dark. `None`: nothing shines
/// through. `dark`: Windows is, which it follows if it is not told otherwise.
pub fn look(settings: &str, dark: bool) -> Option<(i32, bool)> {
    let v: Value = serde_json::from_str(settings).ok()?;
    let is = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
    let dark = match is("theme") {
        "dark" => true,
        "light" => false,
        _ => dark,
    };
    let kind = match (is("material"), is("backdrop")) {
        ("solid", _) => return None,
        ("mica_alt", _) => 4,
        // So that older ones understand their settings, it is written down like this.
        ("acrylic", _) | (_, "acrylic") => 3,
        _ => 2,
    };
    (!dark || is("dark_shade") != "pure").then_some((kind, dark))
}

/// What our own version of Arke has written on a window: the material behind it, 0 for none, and whether it is dark. `None`: it is not ours.
pub fn told(mark: usize) -> Option<Option<(i32, bool)>> {
    (mark & 0x1_0000 != 0).then(|| ((2..=4).contains(&(mark & 0xff))).then_some(((mark & 0xff) as i32, mark & 0x100 != 0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn answer(change: impl Fn(&mut Value)) -> Option<Setup> {
        let at = |f: &str| format!("https://github.com/pmwork-personal/smooth-lens/releases/download/v0.15.1/{f}");
        let mut v = serde_json::json!({
            "tag_name": "v0.15.1", "draft": false, "prerelease": false,
            "assets": [
                { "name": "lens-0.15.1.exe", "size": 67_799_552, "browser_download_url": at("lens-0.15.1.exe") },
                { "name": "lens-0.15.1-setup.exe", "size": 21_810_000, "browser_download_url": at("lens-0.15.1-setup.exe") },
                { "name": "lens-0.15.1-setup.exe.minisig", "size": 300, "browser_download_url": at("lens-0.15.1-setup.exe.minisig") },
            ]
        });
        change(&mut v);
        newest(&v.to_string())
    }
    #[test]
    fn the_newest_installer() {
        let s = answer(|_| {}).unwrap();
        assert_eq!((s.version.as_str(), s.file.as_str(), s.size), ("0.15.1", "lens-0.15.1-setup.exe", 21_810_000));
        assert!(s.url.ends_with("/lens-0.15.1-setup.exe") && s.signature.ends_with(".minisig"));
        // Nothing without a signature, from elsewhere, not for everybody, or far too large.
        assert_eq!(answer(|v| drop(v["assets"].as_array_mut().unwrap().pop())), None);
        assert_eq!(answer(|v| v["assets"][1]["browser_download_url"] = "https://github.com/Other/smooth-lens/releases/download/v0.15.1/lens-0.15.1-setup.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][2]["browser_download_url"] = "http://github.com/pmwork-personal/smooth-lens/releases/download/v0.15.1/a".into()), None);
        assert_eq!(answer(|v| v["prerelease"] = true.into()), None);
        assert_eq!(answer(|v| v["tag_name"] = "v0.16.0-rc.1".into()), None);
        assert_eq!(answer(|v| v["tag_name"] = r"v..\x".into()), None);
        assert_eq!(answer(|v| v["assets"][1]["size"] = (1u64 << 40).into()), None);
        assert_eq!(newest(r#"{"message":"rate limit"}"#), None);
    }
    #[test]
    fn a_signature_is_for_one_file_of_one_version() {
        let s = answer(|_| {}).unwrap();
        assert!(meant("timestamp:1 file:lens-0.15.1-setup.exe version:0.15.1", &s));
        assert!(!meant("timestamp:1 file:lens-0.14.0-setup.exe version:0.14.0", &s));
        assert!(!meant("file:lens-0.15.1.exe version:0.15.1", &s) && !meant("", &s));
    }
    #[test]
    fn what_shines_through() {
        assert_eq!(look("{}", true), Some((2, true)));
        assert_eq!(look(r#"{"theme":"dark","material":"mica","backdrop":"acrylic"}"#, false), Some((3, true)));
        assert_eq!(look(r#"{"theme":"system","material":"mica_alt"}"#, false), Some((4, false)));
        // Pure black is only there in the dark.
        assert_eq!(look(r#"{"theme":"dark","dark_shade":"pure"}"#, true), None);
        assert_eq!(look(r#"{"theme":"light","dark_shade":"pure"}"#, true), Some((2, false)));
        assert_eq!((look(r#"{"material":"solid"}"#, true), look("no", true)), (None, None));
    }
    #[test]
    fn what_our_own_version_says() {
        assert_eq!((told(0), told(3)), (None, None));
        assert_eq!(told(0x1_0102), Some(Some((2, true))));
        assert_eq!((told(0x1_0004), told(0x1_0100)), (Some(Some((4, false))), Some(None)));
    }
    #[test]
    fn only_the_accent_changes() {
        let was = "{\n  \"theme\": \"dark\",\n  \"accent\": \"#8e4ec6\",\n  \"tabs\": [1.5, {\"a\": null}],\n  \"wide\": 18446744073709551615\n}";
        let (now, old) = with_accent(was, "#a78bfa").unwrap();
        assert_eq!(old, "#8e4ec6");
        assert_eq!(now, serde_json::to_string_pretty(&serde_json::from_str::<Value>(was).unwrap()).unwrap().replace("#8e4ec6", "#a78bfa"));
        // And back again.
        assert_eq!(with_accent(&now, &old).unwrap().1, "#a78bfa");
        assert_eq!(with_accent(&now, "#A78BFA"), None, "it has it already");
        assert_eq!(with_accent("{}", "#a78bfa").unwrap().1, "arke");
        for no in ["", "[]", "{\"accent\": 5}", "{\"accent\": \"#8e4e"] {
            assert_eq!(with_accent(no, "#a78bfa"), None, "{no}");
        }
    }
}
