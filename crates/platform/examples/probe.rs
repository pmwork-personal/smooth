//! Print what the modules see. `cargo run -p smooth-platform --example probe -- wins apps`
use smooth_platform::*;
use std::time::Instant;
fn show<T: std::fmt::Debug>(what: &'static str) -> Post<T> {
    std::sync::Arc::new(move |v| println!("{what}: {v:?}"))
}
fn wait(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}
fn main() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    for a in std::env::args().skip(1) {
        let t = Instant::now();
        println!("== {a}");
        match a.as_str() {
            "sys" => {
                println!("{:?}", util::system_look());
                for m in util::monitors() {
                    println!("{m:?}");
                }
                println!("local-utc {} idle {} name set: {}", util::local_now() - util::now(), util::idle_seconds(), !util::user_name().is_empty());
            }
            "wins" => {
                let l = wins::Lister::default();
                for (w, aside) in l.list(false) {
                    println!("{} [{}] {} min={} full={:?} left out={aside:?}", w.title.chars().take(24).collect::<String>(), w.aumid, w.exe, w.minimized, wins::fullscreen(w.hwnd));
                }
                let t = Instant::now();
                l.list(false);
                println!("second listing {:?}", t.elapsed());
            }
            "apps" => {
                let v = apps::installed();
                println!("{} apps, {:?}", v.len(), t.elapsed());
                for a in v.iter().step_by((v.len() / 12).max(1)) {
                    println!("{a:?}");
                }
                for a in v.iter().filter(|a| std::env::args().skip(2).any(|n| a.name.to_lowercase().contains(&n.to_lowercase()) || a.target.to_lowercase().contains(&n.to_lowercase()))) {
                    println!("asked for {a:?}");
                }
                println!("games: {:?}", apps::steam().iter().map(|a| &a.name).collect::<Vec<_>>());
                println!("pins: {:#?}", apps::taskbar_pins());
                println!("recent: {}", apps::recent(8).len());
            }
            // What Explorer has in its tray. Only asks.
            "missed" => {
                for f in tray_missed::search() {
                    let path = util::process_path(wins::pid(util::hwnd(f.hwnd))).unwrap_or_default();
                    println!("{} uid {} guid {} picture {:?} of {} windows", util::file_stem(&path), f.uid, f.guid != 0, f.image.map(|p| (p.w, p.h)), f.windows.len());
                }
                println!("{:?}", t.elapsed());
            }
            "dump" => {
                let mut v = apps::installed();
                v.extend(apps::steam());
                v.sort_by_key(|a| a.name.to_lowercase());
                v.dedup_by(|a, b| a.id == b.id);
                println!("{} apps, {:?}", v.len(), t.elapsed());
                let l = smooth_core::start::list(v.iter().map(|a| (a.id.as_str(), a.name.as_str(), &a.shelf)), "Games", "Windows tools");
                let name = |id: &String| v.iter().find(|a| a.id == *id).map_or("", |a| a.name.as_str());
                for f in &l.folders {
                    println!("[{}] {}: {}", f.name, f.apps.len(), f.apps.iter().map(name).collect::<Vec<_>>().join(" | "));
                }
                for (c, apps) in &l.loose {
                    println!("{c} {}: {}", apps.len(), apps.iter().map(name).collect::<Vec<_>>().join(" | "));
                }
            }
            "start" => {
                let mut v = apps::installed();
                v.extend(apps::steam());
                let all: Vec<(&str, &str, &str)> = v.iter().map(|a| (a.id.as_str(), a.target.as_str(), a.name.as_str())).collect();
                let found = apps::start_pins().unwrap_or_default();
                let known = smooth_core::start::known(&found, &all);
                println!("{} pinned, {} of them apps, {:?}", found.len(), known.iter().filter(|k| !k.is_empty()).count(), t.elapsed());
                // Tiles that were read before: a name, a tab and an id in each line. Start is not opened for this.
                if let Some(t) = std::env::var_os("TILES").and_then(|f| std::fs::read_to_string(f).ok()) {
                    let name = |id: &String| all.iter().find(|a| a.0 == id).map_or(String::new(), |a| a.2.to_string());
                    let tiles: Vec<_> = t.lines().filter_map(|l| l.split_once('\t')).map(|l| (l.0.to_string(), l.1.to_string())).collect();
                    for (folder, apps) in smooth_core::start::sort(&known.iter().map(|k| (k.clone(), name(k))).collect::<Vec<_>>(), &tiles).expect("they do not fit together") {
                        println!("[{folder}] {}", apps.iter().map(name).collect::<Vec<_>>().join(", "));
                    }
                    continue;
                }
                for id in &known {
                    println!("{} {id}", all.iter().find(|a| a.0 == id).map_or("(not in the list of apps)", |a| a.2));
                }
            }
            // The same reading as for Start, from windows that are open anyway. Only counts, no contents.
            "tiles" => {
                use windows::Win32::UI::Accessibility::*;
                let ui = start::reader().unwrap();
                let list = wins::Lister::default().list(false);
                for h in taskbar::explorer_bars().into_iter().chain(list.iter().map(|w| util::hwnd(w.0.hwnd))) {
                    let Ok(root) = (unsafe { ui.ElementFromHandle(h) }) else { continue };
                    let ids: std::collections::BTreeSet<String> = unsafe {
                        let all = root.FindAll(TreeScope_Subtree, &ui.RawViewCondition().unwrap()).unwrap();
                        (0..all.Length().unwrap().min(400)).filter_map(|i| Some(all.GetElement(i).ok()?.CurrentAutomationId().ok()?.to_string())).filter(|id| !id.is_empty()).collect()
                    };
                    let counts: Vec<usize> = ids.iter().filter_map(|id| start::inside(&ui, &root, id).ok()).map(|v| v.len()).collect();
                    println!("{} ids, {} read, most inside one: {:?}", ids.len(), counts.len(), counts.iter().max());
                }
            }
            "quiet" => {
                let q = quiet::Quiet::new().expect("no manager");
                let was = q.on();
                println!("on: {was:?}, chosen: {:?}", quiet::chosen());
                // Writes what is there already, so nothing changes.
                if let Some(on) = was {
                    println!("the same again: {:?}, then {:?} {:?}", quiet::set(on), q.on(), quiet::chosen());
                }
                println!("{:?}", t.elapsed());
                let t = Instant::now();
                assert!((0..100).all(|_| q.on() == was));
                println!("100 looks: {:?}", t.elapsed());
            }
            "icons" => {
                for id in
                    apps::taskbar_pins().into_iter().map(|p| p.id).chain(apps::installed().into_iter().rev().take(std::env::var("ICONS").ok().and_then(|n| n.parse().ok()).unwrap_or(24)).map(|a| a.id))
                {
                    let t = Instant::now();
                    println!("{id}: {:?} {:?}", apps::icon(&id, 64, false), t.elapsed());
                }
            }
            "audio" => {
                let tx = audio::start(show("sound"));
                let _ = tx.send(audio::Cmd::Watch(true));
                audio::listen(String::new(), show("levels"));
                wait(700);
                audio::stop_listening();
            }
            "media" => {
                let _tx = media::start(show("track"), show("players"));
                wait(900);
            }
            "net" => {
                let tx = net::start(show("net"), show("device"));
                let _ = tx.send(net::Cmd::Scan);
                let _ = tx.send(net::Cmd::Devices);
                wait(4000);
            }
            // Without their names, so that the answer can be shown to somebody else.
            "devices" => {
                let one = |d: &net::Bluetooth| println!("  {:?}, connected: {}, battery: {:?}", d.kind, d.connected, d.battery);
                let t = Instant::now();
                let list = std::sync::Arc::new(move |n: net::Net| {
                    println!("{} devices after {:?}", n.devices.len(), t.elapsed());
                    n.devices.iter().for_each(one);
                });
                let tx = net::start(list, show("one came or left"));
                let _ = tx.send(net::Cmd::Devices);
                wait(3000);
                let _ = tx.send(net::Cmd::WatchDevices(true));
                wait(3000);
            }
            "power" => {
                println!("{:?} {:?}", power::battery(), power::mode());
                println!("{:?}", power::plans());
                let tx = power::brightness(show("screens"));
                let _ = tx.send(power::Cmd::Refresh);
                wait(2500);
            }
            "stats" => {
                let mut s = stats::Sampler::default();
                let ask = stats::Ask { disks: true, disk_activity: true, gpu: true, celsius: true, ..Default::default() };
                s.sample(&ask);
                s.top(5, stats::By::Cpu, &Default::default());
                wait(500);
                let t = Instant::now();
                println!("{:?} in {:?}", s.sample(&ask), t.elapsed());
                let t = Instant::now();
                println!("{:#?} in {:?}", s.top(4, stats::By::Cpu, &Default::default()), t.elapsed());
            }
            "clip" => println!(
                "{}",
                match clipboard::read_changed(0, &mut 0) {
                    Some(clipboard::Clip::Text(t)) => format!("text, {} characters", t.chars().count()),
                    Some(clipboard::Clip::Files(f)) => format!("{} files", f.len()),
                    Some(clipboard::Clip::Image(p)) => format!("{p:?}"),
                    Some(clipboard::Clip::Png(b)) => format!("PNG, {} bytes", b.len()),
                    None => "nothing".into(),
                }
            ),
            "notes" => {
                let _tx = notify::start(std::sync::Arc::new(|e| match e {
                    notify::Event::Quiet(on) => println!("do not disturb: {on}"),
                    notify::Event::Loud => println!("do not disturb stays as it is"),
                    notify::Event::Denied => println!("denied"),
                    notify::Event::All(v, new) => println!("{} notes from {:?}, new {new:?}", v.len(), v.iter().map(|n| &n.app).collect::<Vec<_>>()),
                }));
                wait(2500);
            }
            // How long it takes to see what is under the bar. Only numbers, never which.
            "behind" => {
                for area in [(0, 2060, 5120, 2160), (0, 1300, 5120, 2160), (5120, 1928, 6560, 2028)] {
                    let t = Instant::now();
                    let n = (0..50).fold(0, |_, _| smooth_platform::behind::list(area).len());
                    println!("{area:?}: {n} windows, {:?} each", t.elapsed() / 50);
                }
            }
            // Only how much is in it, never what.
            "phone" => {
                let card = smooth_platform::phone::card();
                println!("card: {:?} bytes", card.as_ref().map(|c| c.len()));
                if let Some(p) = card.and_then(|c| smooth_core::phone::parse(&c)) {
                    let sizes: Vec<_> = p.images.iter().map(|b| smooth_platform::image::decode(b, 128).map(|i| (i.w, i.h)).ok()).collect();
                    println!(
                        "name {} battery {} signs {} device {} links {} recent {} pictures {sizes:?}",
                        !p.name.is_empty(),
                        !p.battery.is_empty(),
                        p.signs.len(),
                        p.device.is_some(),
                        p.links.len(),
                        p.recent.len()
                    );
                }
            }
            // Only how many, never which.
            "finders" => {
                for q in ["readme", "smooth", "ext:pdf", "design notes", "zzqqxx"] {
                    let t = Instant::now();
                    let e = files::everything(q, 8).map(|v| v.len());
                    let (te, t) = (t.elapsed(), Instant::now());
                    let a = files::arke(q, 8).map(|v| v.len());
                    println!("{q}: Everything {e:?} in {te:?}, Arke {a:?} in {:?}", t.elapsed());
                }
            }
            "files" => {
                for q in ["smooth", "zdj", "pdf"] {
                    let t = Instant::now();
                    let r = files::search(q, 8);
                    println!("{q}: {:?} in {:?}", r.map(|v| v.len()), t.elapsed());
                    let t = Instant::now();
                    println!("  elsewhere: {} in {:?}", files::elsewhere(q, 8).len(), t.elapsed());
                }
            }
            // Time to switch to Xbox mode and back.
            "xbox" => {
                wins::watch_xbox(show("xbox mode"));
                wait(60000);
            }
            "tidy" => util::give_back(),
            // Time to look at the process from outside.
            "pause" => wait(4000),
            "tray" => {
                let (tx, rx) = std::sync::mpsc::channel();
                tray::start(std::sync::Arc::new(move |e| {
                    let _ = tx.send(e);
                }));
                wait(3000);
                tray::stop();
                let last = rx.try_iter().filter_map(|e| if let tray::Event::Icons(v) = e { Some(v) } else { None }).last().unwrap_or_default();
                for i in last {
                    let exe = util::process_path(tray::owner_pid(&i)).unwrap_or_default();
                    println!("{} uid={} hidden={} of windows={} picture={}", exe.rsplit('\\').next().unwrap_or(""), i.uid, i.hidden, i.of_windows(), i.image.is_some());
                }
            }
            "wall" => {
                let p = wallpaper::current(100, 100);
                if let wallpaper::Picture::File(f) = &p {
                    println!("{f}");
                }
                let mut x = wallpaper::pixels(&p, 320, 180);
                println!("accent {:?}", smooth_core::color::accent(&x.rgba()).map(|c| c.hex()));
                x.blur(8);
                println!("{} choices", wallpaper::choices(60).len());
            }
            "web" => println!("{:?}", web::get("https://api.open-meteo.com/v1/forecast?latitude=52&longitude=21&current=temperature_2m").map(|t| t.len())),
            "privacy" => {
                privacy::watch(show("in use"));
                wait(200);
            }
            _ => println!("unknown"),
        }
        println!("   {:?}", t.elapsed());
    }
}
