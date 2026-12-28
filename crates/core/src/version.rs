//! Which of the many tags of a project are worth a line in a list of versions.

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

/// One version for each place on the main line, the oldest first: the finished ones, and of a branch with `5.2`, `5.2.1`,
/// `5.2.2` ... only `5.2`. Where nothing was ever finished, the ones to try out; where no tag has a number, all.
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
    list.into_iter().cloned().collect()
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
        // Nothing is finished yet, and no numbers at all.
        assert_eq!(best(&[v(1, false, "0.1a1"), v(2, false, "0.1b1")]).len(), 2);
        assert_eq!(best(&[v(1, false, "stable"), v(2, false, "tested")]).len(), 2);
        assert!(best(&[]).is_empty());
    }
}
