//! Which of the many tags of a project are worth a line in a list of versions.

use std::collections::HashMap;

/// A tag, and where it stands on the main line.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub step: u32,
    /// It was made on a branch beside the main line. Then `step` is the place from which that branch went off.
    pub beside: bool,
    pub name: String,
}

/// `3.0-rc1`, `v5.2a1`, `1.0.dev3`, `6.0.0-M2`: a version to try out, before the real one.
/// OpenSSL's `1_1_1b` is a real one: a single letter needs a number behind it.
fn to_try_out(name: &str) -> bool {
    let s = name.to_ascii_lowercase();
    let letter = |c: char| c.is_ascii_alphabetic();
    let mut rest = &s[..];
    let mut number_before = false;
    while let Some(from) = rest.find(letter) {
        let (before, tail) = rest.split_at(from);
        number_before |= before.contains(|c: char| c.is_ascii_digit());
        let (word, after) = tail.split_at(tail.find(|c| !letter(c)).unwrap_or(tail.len()));
        let known = match word {
            "a" | "b" | "c" | "m" => after.starts_with(|c: char| c.is_ascii_digit()),
            "alpha" | "beta" | "rc" | "cr" | "pre" | "preview" | "dev" | "milestone" | "snapshot" | "nightly"
            | "canary" | "next" | "insiders" | "ea" | "experimental" => true,
            _ => false,
        };
        if number_before && known {
            return true;
        }
        rest = after;
    }
    false
}

/// The numbers of a version, and what stands before them: `v2.6.39` is 2, 6, 39, and `OpenSSL_1_1_1b` is 1, 1, 1.
fn numbers(name: &str) -> (&str, Vec<u64>) {
    let from = name.find(|c: char| c.is_ascii_digit()).unwrap_or(name.len());
    let end = name[from..].find(|c: char| !c.is_ascii_digit() && !".-_".contains(c)).map_or(name.len(), |n| from + n);
    let all = name[from..end].split(['.', '-', '_']).map_while(|x| x.parse().ok()).collect();
    (name[..from].trim_end_matches(['v', 'V']), all)
}
/// Without the versions that stand in a wrong place between the others. A late repair of an old version (`0.14.10` behind
/// `17.0.0`) says nothing about the time in which it stands, and neither does `16.13.1` when its branch began before
/// `16.13.0`. When most of them were in a wrong place, the project counts in another way, and all stay.
fn in_order(list: Vec<&Version>) -> Vec<&Version> {
    let all: Vec<(&str, Vec<u64>)> = list.iter().map(|v| numbers(&v.name)).collect();
    // One from beside the main line that repairs a version of the main line, but stands before it.
    let early = |k: usize| {
        let (series, mine) = &all[k];
        let repairs = |(v, (other, n)): (&&Version, &(&str, Vec<u64>))| {
            !v.beside && other == series && n.len() > 1 && mine.len() > 1 && n[..2] == mine[..2] && n < mine
        };
        list[k].beside && list[k + 1..].iter().zip(&all[k + 1..]).any(repairs)
    };
    let mut highest: HashMap<&str, &Vec<u64>> = HashMap::new();
    let mut good = vec![];
    for (k, (series, mine)) in all.iter().enumerate() {
        let fits = !early(k) && highest.get(series).is_none_or(|h| mine >= *h);
        if fits {
            highest.insert(series, mine);
        }
        good.push(fits);
    }
    if 2 * good.iter().filter(|g| **g).count() < list.len() {
        return list;
    }
    list.into_iter().zip(good).filter(|x| x.1).map(|x| x.0).collect()
}

/// One version for each place on the main line, the oldest first: the finished ones, and of a branch with `5.2`, `5.2.1`,
/// `5.2.2` ... only `5.2`. None that stands behind a higher one, see [`in_order`]. Where nothing was ever finished, the ones to try out; where no tag has a number, all.
pub fn best(all: &[Version]) -> Vec<Version> {
    let numbered = |v: &&Version| v.name.contains(|c: char| c.is_ascii_digit());
    let mut list: Vec<&Version> = all.iter().filter(numbered).collect();
    if list.is_empty() {
        list = all.iter().collect();
    }
    // A project with several packages has `v19.2.0` for itself and `plugin@7.1.0` for the others.
    let own = |v: &&Version| v.name.trim_start_matches(['v', 'V']).starts_with(|c: char| c.is_ascii_digit());
    if list.iter().any(own) {
        list.retain(|v| own(v) || !v.name.contains('@'));
    }
    if list.iter().any(|v| !to_try_out(&v.name)) {
        list.retain(|v| !to_try_out(&v.name));
    }
    list.sort_by_key(|v| (v.step, v.beside, v.name.chars().count(), &v.name));
    list.dedup_by_key(|v| v.step);
    in_order(list).into_iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finished_or_not() {
        for x in
            ["3.0-rc1", "v5.2a1", "5.2b1", "1.0.dev3", "6.0.0-M2", "v2.0.0-beta.3", "2.0RC1", "v1.0-preview", "3.0c1"]
        {
            assert!(to_try_out(x), "{x}");
        }
        assert!(to_try_out("v0.0.0-experimental-27659559e"));
        for x in [
            "5.2",
            "v2.98.0",
            "OpenSSL_1_1_1b",
            "release-2024-01-01",
            "beta1",
            "react@18.2.0",
            "v1.0-final",
            "go1.26",
            "rc",
        ] {
            assert!(!to_try_out(x), "{x}");
        }
    }

    #[test]
    fn one_for_each_place() {
        let v = |step, beside, name: &str| Version { step, beside, name: name.into() };
        let all = [
            v(3, false, "1.0rc1"),
            v(5, false, "1.0"),
            v(5, true, "1.0.1"),
            v(9, true, "2.0a1"),
            v(9, true, "2.0.10"),
            v(9, true, "2.0.1"),
            v(9, true, "2.0"),
            v(12, false, "stable"),
            v(14, true, "3.0b1"),
        ];
        assert_eq!(best(&all), [v(5, false, "1.0"), v(9, true, "2.0")]);
        // The packages of a project beside its own versions. When it has none of its own, theirs count.
        let more = [v(1, false, "plugin@4.0.0"), v(2, false, "v19.0.0"), v(3, false, "release-1.2")];
        assert_eq!(best(&more), more[1..]);
        assert_eq!(best(&more[..1]), more[..1]);
        // As in React: a late repair of an old version, and one whose branch began before the version that it repairs.
        let react = [
            v(1, false, "v16.12.0"),
            v(2, true, "v16.13.1"),
            v(3, false, "v16.13.0"),
            v(5, true, "v17.0.0"),
            v(6, true, "0.14.10"),
            v(7, false, "v18.0.0"),
        ];
        let names = |l: &[Version]| best(l).into_iter().map(|v| v.name).collect::<Vec<_>>();
        assert_eq!(names(&react), ["v16.12.0", "v16.13.0", "v17.0.0", "v18.0.0"]);
        assert_eq!(names(&react[1..]), ["v16.13.0", "v17.0.0", "v18.0.0"]);
        // As in Linux and in Git: all of them stay.
        let linux = [v(1, false, "v2.6.39"), v(2, false, "v3.0"), v(3, false, "v3.10"), v(4, false, "v3.10.1")];
        assert_eq!(best(&linux), linux);
        // Years first, small numbers later: another way to count, and no reason to lose the new ones.
        let years = [v(1, false, "2019.1"), v(2, false, "1.0"), v(3, false, "1.1"), v(4, false, "1.2")];
        assert_eq!(best(&years), years);
        assert_eq!(numbers("OpenSSL_1_1_1b"), ("OpenSSL_", vec![1, 1, 1]));
        assert_eq!(numbers("stable"), ("stable", vec![]));
        // Nothing is finished yet, and no numbers at all.
        assert_eq!(best(&[v(1, false, "0.1a1"), v(2, false, "0.1b1")]).len(), 2);
        assert_eq!(best(&[v(1, false, "stable"), v(2, false, "tested")]).len(), 2);
        assert!(best(&[]).is_empty());
    }
}
