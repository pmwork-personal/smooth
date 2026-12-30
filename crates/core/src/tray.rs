//! Which notification icons are on the bar, which wait in the panel above it, and in what order.

/// The icons of the panel and of the bar, as places in `keys`. `all`: everything is on the bar as long as nothing is pinned.
pub fn split(keys: &[String], pins: &[String], order: &[String], all: bool) -> (Vec<usize>, Vec<usize>) {
    // Those that were never moved come last, as they arrived.
    let rank = |i: &usize| order.iter().position(|o| *o == keys[*i]).unwrap_or(usize::MAX);
    let mut loose: Vec<usize> = (0..keys.len()).filter(|i| !pins.contains(&keys[*i])).collect();
    loose.sort_by_key(rank);
    if pins.is_empty() && all {
        return (vec![], loose);
    }
    // A program may have more than one icon that cannot be told apart.
    let all = |p: &String| keys.iter().enumerate().filter(|(_, k)| *k == p).map(|(i, _)| i).collect::<Vec<_>>();
    (loose, pins.iter().flat_map(all).collect())
}

/// The same with one of them somewhere else: on the bar or not, and how many come before it there.
pub fn carry((mut loose, mut pinned): (Vec<usize>, Vec<usize>), icon: usize, to_bar: bool, at: usize) -> (Vec<usize>, Vec<usize>) {
    loose.retain(|i| *i != icon);
    pinned.retain(|i| *i != icon);
    let row = if to_bar { &mut pinned } else { &mut loose };
    row.insert(at.min(row.len()), icon);
    (loose, pinned)
}

/// What to remember. Icons of programs that do not run just now keep their places between the others.
pub fn settle(pins: &mut Vec<String>, order: &mut Vec<String>, all: &mut bool, loose: &[String], pinned: &[String]) {
    if pins.is_empty() && *all && loose.is_empty() {
        // Everything is still there, only in another order.
        *order = merge(order, pinned, &[]);
        return;
    }
    *pins = merge(pins, pinned, loose);
    *order = merge(order, loose, pinned);
    // Whoever takes the last one down does not want all of them up there.
    *all &= !pins.is_empty();
}
fn merge(old: &[String], shown: &[String], elsewhere: &[String]) -> Vec<String> {
    let mut new = shown.to_vec();
    let mut before: Option<&String> = None;
    for k in old {
        if !shown.contains(k) && !elsewhere.contains(k) {
            let at = before.and_then(|b| new.iter().position(|n| n == b)).map_or(0, |i| i + 1);
            new.insert(at, k.clone());
        }
        if !elsewhere.contains(k) {
            before = Some(k);
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }
    #[test]
    fn every_icon_is_in_one_place() {
        let keys = v("a b c d");
        assert_eq!(split(&keys, &[], &[], true), (vec![], vec![0, 1, 2, 3]));
        assert_eq!(split(&keys, &[], &v("d b"), true), (vec![], vec![3, 1, 0, 2]));
        assert_eq!(split(&keys, &[], &[], false), (vec![0, 1, 2, 3], vec![]));
        // One that does not run is not shown.
        assert_eq!(split(&keys, &v("c gone a"), &v("d"), true), (vec![3, 1], vec![2, 0]));
    }
    #[test]
    fn carried_from_row_to_row() {
        let rows = (vec![0, 1], vec![2, 3]);
        assert_eq!(carry(rows.clone(), 0, true, 1), (vec![1], vec![2, 0, 3]));
        assert_eq!(carry(rows.clone(), 3, false, 9), (vec![0, 1, 3], vec![2]));
        assert_eq!(carry(rows.clone(), 1, false, 0), (vec![1, 0], vec![2, 3]));
        assert_eq!(carry(rows, 2, true, 1), (vec![0, 1], vec![3, 2]));
    }
    #[test]
    fn what_is_not_running_keeps_its_place() {
        let (mut pins, mut order, mut all) = (v("a gone b"), v("x"), true);
        settle(&mut pins, &mut order, &mut all, &v("y x"), &v("b a c"));
        assert_eq!((pins.clone(), order.clone()), (v("b a gone c"), v("y x")));
        settle(&mut pins, &mut order, &mut all, &v("a y x"), &v("b c"));
        assert_eq!(order, v("a y x"));
        assert!(pins.contains(&"gone".into()) && !pins.contains(&"a".into()) && all);
    }
    #[test]
    fn the_last_one_taken_down_stays_down() {
        let (mut pins, mut order, mut all) = (v("a"), vec![], true);
        settle(&mut pins, &mut order, &mut all, &v("a b"), &[]);
        assert!(pins.is_empty() && !all);
        assert_eq!(split(&v("a b"), &pins, &order, all), (vec![0, 1], vec![]));
    }
    #[test]
    fn all_of_them_in_another_order() {
        let (mut pins, mut order, mut all) = (vec![], vec![], true);
        settle(&mut pins, &mut order, &mut all, &[], &v("b a"));
        assert!(pins.is_empty() && all);
        assert_eq!(split(&v("a b"), &pins, &order, all).1, [1, 0]);
    }
}
