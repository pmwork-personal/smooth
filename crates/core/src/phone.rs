//! What Phone Link has to say. It writes a card for the Start of Windows, in a format anybody can read ("Adaptive Cards"). Only what is
//! needed of it is taken, wherever it stands; whatever else is in there is left alone.
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub title: String,
    pub text: String,
    /// What a click opens.
    pub url: String,
    /// Which of the pictures.
    pub image: Option<usize>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phone {
    pub name: String,
    pub battery: String,
    /// Small signs, and what they mean.
    pub signs: Vec<Entry>,
    /// The phone itself.
    pub device: Option<Entry>,
    /// Messages, calls and so on.
    pub links: Vec<Entry>,
    /// What stands over the recent things.
    pub heading: String,
    pub recent: Vec<Entry>,
    /// The files of the pictures.
    pub images: Vec<Vec<u8>>,
}

/// `None` if this is no card, or says nothing.
pub fn parse(json: &str) -> Option<Phone> {
    let v: Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
    let mut p = Phone::default();
    walk(v.get("body")?, &mut p, 0);
    (!p.name.is_empty() || !p.links.is_empty()).then_some(p)
}
/// A card comes from another program, so a click on it opens only what belongs there.
fn allowed(url: &str) -> bool {
    ["ms-phone:", "ms-settings:"].iter().any(|s| url.get(..s.len()).is_some_and(|u| u.eq_ignore_ascii_case(s)))
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("").trim()
}
fn is(v: &Value, k: &str, what: &str) -> bool {
    text(v, k).eq_ignore_ascii_case(what)
}
const DEEP: usize = 40;

fn walk(v: &Value, p: &mut Phone, deep: usize) {
    if deep > DEEP {
        return;
    }
    let Some(o) = v.as_object() else {
        return v.as_array().into_iter().flatten().for_each(|x| walk(x, p, deep + 1));
    };
    if let Some(url) = v.get("selectAction").map(|a| text(a, "url")).filter(|u| allowed(u)) {
        let (mut texts, mut image) = (vec![], None);
        inside(v, &mut texts, &mut image, p, deep);
        let mut texts = texts.into_iter();
        let e = Entry { title: texts.next().unwrap_or_default(), text: texts.next().unwrap_or_default(), url: url.into(), image };
        match (e.title.is_empty(), e.text.is_empty()) {
            (true, _) if p.device.is_none() => p.device = Some(e),
            (true, _) => {}
            (_, true) => p.links.push(e),
            _ => p.recent.push(e),
        }
        return;
    }
    if is(v, "type", "Image") {
        let what = [text(v, "tooltip"), text(v, "altText")].into_iter().find(|t| !t.is_empty());
        if let Some((what, image)) = what.and_then(|w| Some((w, picture(v, p)?))) {
            p.signs.push(Entry { title: what.into(), image: Some(image), ..Default::default() });
        }
    } else if is(v, "type", "TextBlock") {
        let t = text(v, "text");
        if is(v, "style", "heading") {
            p.heading = t.into();
        } else if p.name.is_empty() && is(v, "weight", "Bolder") {
            p.name = t.into();
        } else if p.battery.is_empty() && t.ends_with('%') {
            p.battery = t.into();
        }
    }
    o.iter().filter(|(k, _)| *k != "preview").for_each(|(_, x)| walk(x, p, deep + 1));
}
/// All texts below, and the first picture.
fn inside(v: &Value, texts: &mut Vec<String>, image: &mut Option<usize>, p: &mut Phone, deep: usize) {
    if deep > DEEP {
        return;
    }
    if is(v, "type", "TextBlock") && !text(v, "text").is_empty() {
        texts.push(text(v, "text").into());
    }
    if image.is_none() && is(v, "type", "Image") {
        *image = picture(v, p);
    }
    match v {
        Value::Array(a) => a.iter().for_each(|x| inside(x, texts, image, p, deep + 1)),
        // `preview` is what Windows shows when somebody points at it.
        Value::Object(o) => o.iter().filter(|(k, _)| *k != "preview" && *k != "selectAction").for_each(|(_, x)| inside(x, texts, image, p, deep + 1)),
        _ => {}
    }
}
fn picture(v: &Value, p: &mut Phone) -> Option<usize> {
    let data = text(v, "url").strip_prefix("data:image/")?.split_once(";base64,")?.1;
    p.images.push(base64(data)?);
    Some(p.images.len() - 1)
}
pub fn base64(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut bits, mut n) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for b in s.bytes().filter(|b| !b.is_ascii_whitespace()).take_while(|b| *b != b'=') {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        (bits, n) = (bits << 6 | v as u32, n + 6);
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const CARD: &str = r#"{"type":"AdaptiveCard","body":[
        {"type":"ColumnSet","selectAction":{"type":"Action.OpenUrl","url":"ms-phone:?a=1"},"columns":[{"items":[{"type":"ImageSet","images":[{"type":"Image","url":"data:image/png;base64,YWJj"},{"type":"Image","url":"data:image/png;base64,ZA=="}]}]}]},
        {"type":"TextBlock","weight":"Bolder","horizontalAlignment":"Center","text":"Ada's phone"},
        {"type":"ColumnSet","columns":[{"items":[{"type":"Image","tooltip":"Connected","url":"data:image/png;base64,ZWY="}]},{"items":[{"type":"Container","items":[{"type":"TextBlock","size":"small","text":"82%"}]}]}]},
        {"type":"Container","items":[{"type":"ColumnSet","selectAction":{"url":"ms-phone:messages"},"columns":[{"items":[{"type":"Image","url":"data:image/png;base64,Zw=="}]},{"items":[{"type":"TextBlock","text":"Messages"}]}]}]},
        {"type":"TextBlock","weight":"bolder","style":"heading","text":"Recent"},
        {"type":"ColumnSet","selectAction":{"url":"MS-Phone:phonenotifications?x"},"columns":[{"items":[{"type":"TextBlock","text":"Olek"},{"type":"TextBlock","text":"See you"}]}],"preview":{"body":[{"type":"TextBlock","text":"not this"}]}},
        {"type":"ColumnSet","selectAction":{"url":"file:///C:/bad.exe"},"columns":[{"items":[{"type":"TextBlock","text":"Free money"},{"type":"TextBlock","text":"Click"}]}]}
    ]}"#;
    #[test]
    fn a_card_is_read() {
        let p = parse(CARD).unwrap();
        assert_eq!((p.name.as_str(), p.battery.as_str(), p.heading.as_str()), ("Ada's phone", "82%", "Recent"));
        assert_eq!(p.signs, [Entry { title: "Connected".into(), image: Some(1), ..Default::default() }]);
        assert_eq!(p.device.as_ref().unwrap().image, Some(0));
        assert_eq!(p.links, [Entry { title: "Messages".into(), text: String::new(), url: "ms-phone:messages".into(), image: Some(2) }]);
        assert_eq!(p.recent, [Entry { title: "Olek".into(), text: "See you".into(), url: "MS-Phone:phonenotifications?x".into(), image: None }]);
        assert_eq!(p.images, [b"abc".to_vec(), b"ef".to_vec(), b"g".to_vec()]);
    }
    #[test]
    fn anything_else_is_none() {
        for s in ["", "{", "[]", "{\"body\":7}", "{\"body\":[]}", "null"] {
            assert_eq!(parse(s), None);
        }
        let deep = format!("{{\"body\":{}1{}}}", "[".repeat(100), "]".repeat(100));
        assert_eq!(parse(&deep), None);
        assert_eq!((base64("YWJj\nZA=="), base64("a-b")), (Some(b"abcd".to_vec()), None));
    }
}
