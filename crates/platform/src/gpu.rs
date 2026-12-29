//! The graphics card: how busy it is and how much of its memory is in use, by the counters Task Manager is built on, so it
//! does not matter who made it.
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Performance::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Gpu {
    pub name: String,
    /// 0–1.
    pub load: f32,
    /// Memory of its own, in bytes.
    pub used: u64,
    pub total: u64,
}

/// The card with the most memory of its own: name, how the counters call it, and how much that is.
fn card() -> Option<(String, String, u64)> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let all = (0..).map_while(|i| f.EnumAdapters1(i).ok()).filter_map(|a| a.GetDesc1().ok());
        let d = all.filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0).max_by_key(|d| d.DedicatedVideoMemory).filter(|d| d.DedicatedVideoMemory > 0)?;
        Some((crate::util::text(&d.Description), format!("luid_0x{:08x}_0x{:08x}_", d.AdapterLuid.HighPart, d.AdapterLuid.LowPart), d.DedicatedVideoMemory as u64))
    }
}

/// There is no such card any more.
#[derive(Debug)]
pub struct Gone;
pub struct Meter {
    query: PDH_HQUERY,
    engines: PDH_HCOUNTER,
    memory: PDH_HCOUNTER,
    name: String,
    luid: String,
    total: u64,
}
impl Meter {
    /// `None` without a card, or on a Windows that does not count.
    pub fn new() -> Option<Meter> {
        let (name, luid, total) = card()?;
        let mut m = Meter { query: Default::default(), engines: Default::default(), memory: Default::default(), name, luid, total };
        unsafe {
            if PdhOpenQueryW(None, 0, &mut m.query) != 0 {
                return None;
            }
            // The load is a difference, so there has to be something to compare the first reading with.
            let ok = PdhAddEnglishCounterW(m.query, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut m.engines) == 0
                && PdhAddEnglishCounterW(m.query, w!(r"\GPU Adapter Memory(*)\Dedicated Usage"), 0, &mut m.memory) == 0
                && PdhCollectQueryData(m.query) == 0;
            ok.then_some(m)
        }
    }
    /// Nothing while the card sleeps, as the larger one of a laptop does most of the time. `Gone` as after a new driver: then there may be another.
    pub fn read(&self) -> std::result::Result<Option<Gpu>, Gone> {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return Err(Gone);
        }
        let memory = values(self.memory, &self.luid).ok_or(Gone)?;
        if memory.is_empty() {
            return Err(Gone);
        }
        let used = memory.iter().map(|v| v.1).sum::<f64>();
        if used <= 0.0 {
            return Ok(None);
        }
        let load = load(values(self.engines, &self.luid).unwrap_or_default().iter().map(|v| (v.0.as_str(), v.1)), &self.luid);
        Ok(Some(Gpu { name: self.name.clone(), load, used: used as u64, total: self.total }))
    }
}
impl Drop for Meter {
    fn drop(&mut self) {
        if !self.query.is_invalid() {
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}

/// Whether this is in a name, whatever the size of its letters.
fn within(name: &[u16], what: &str) -> bool {
    let same = |a: &u16, b: u8| u8::try_from(*a).is_ok_and(|a| a.eq_ignore_ascii_case(&b));
    name.windows(what.len().max(1)).any(|w| w.iter().zip(what.bytes()).all(|(a, b)| same(a, b)))
}
/// The instances of a counter that belong to this card, with their values, names in small letters. There are thousands, of every program, so
/// nothing is made of the others.
fn values(c: PDH_HCOUNTER, luid: &str) -> Option<Vec<(String, f64)>> {
    unsafe {
        let (mut size, mut n) = (0, 0);
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, None) != PDH_MORE_DATA {
            return None;
        }
        // The names lie behind the items. Counted in items, so that these are aligned.
        let mut buf = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())];
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, Some(buf.as_mut_ptr())) != 0 {
            return None;
        }
        Some(
            buf[..n as usize]
                .iter()
                .filter(|i| i.FmtValue.CStatus == 0 && !i.szName.is_null() && within(i.szName.as_wide(), luid))
                .map(|i| (i.szName.to_string().unwrap_or_default().to_lowercase(), i.FmtValue.Anonymous.doubleValue))
                .collect(),
        )
    }
}
/// Each program has its part of each engine. The busiest of those that draw or compute is what counts. A film keeps a decoder
/// at work, which is a part of its own and leaves the card as free for a game as before; the makers' tools leave it out too.
fn load<'a>(parts: impl Iterator<Item = (&'a str, f64)>, luid: &str) -> f32 {
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (name, v) in parts {
        let works = |e: &str| ["engtype_3d", "engtype_compute", "engtype_cuda", "engtype_graphics", "engtype_high priority compute"].iter().any(|k| e.contains(k));
        if let Some((_, engine)) = name.split_once(luid).filter(|n| works(n.1)) {
            *engines.entry(engine).or_default() += v;
        }
    }
    (engines.into_values().fold(0.0, f64::max) / 100.0).clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_name_is_looked_for_in_any_letters() {
        let name: Vec<u16> = "pid_12_luid_0x00000000_0x0001199C_phys_0".encode_utf16().collect();
        assert!(super::within(&name, "luid_0x00000000_0x0001199c_") && !super::within(&name, "luid_0x00000000_0x00014db5_") && !super::within(&name[..5], "luid_0x"));
    }
    #[test]
    fn the_busiest_engine_counts() {
        let v = [
            ("pid_1_luid_0x00000000_0x0001199c_phys_0_eng_0_engtype_3d", 20.0),
            ("pid_2_luid_0x00000000_0x0001199c_phys_0_eng_0_engtype_3d", 15.0),
            ("pid_2_luid_0x00000000_0x0001199c_phys_0_eng_1_engtype_videodecode", 60.0),
            ("pid_2_luid_0x00000000_0x0001199c_phys_0_eng_4_engtype_copy", 70.0),
            ("pid_2_luid_0x00000000_0x0001199c_phys_0_eng_9_engtype_compute_0", 30.0),
            ("pid_2_luid_0x00000000_0x00014db5_phys_0_eng_0_engtype_3d", 90.0),
            ("odd", 100.0),
        ];
        assert_eq!(super::load(v.into_iter(), "luid_0x00000000_0x0001199c_"), 0.35);
        assert_eq!(super::load([("pid_1_luid_a_eng_0_engtype_3d", 180.0)].into_iter(), "luid_a_"), 1.0);
        assert_eq!(super::load([].into_iter(), "luid_a_"), 0.0);
    }
}
