//! A page can be given away. So the names of the people who made the changes are cut out of everything that goes into it.

use crate::{words, Error};
use grepback_git::refs::Repo;
use grepback_git::Oid;
use std::collections::{HashMap, HashSet};

pub struct People {
    /// First word of a name -> the other words of all names that start with it. All without marks and in small letters,
    /// each name also with its last word in front: `Example, Sara`.
    whole: HashMap<String, Vec<Vec<String>>>,
    /// Single words of names. Such a word is answered when somebody types it, but nothing brings it up by itself.
    pub parts: HashSet<String>,
    /// The same in small letters and without marks.
    bare: HashSet<String>,
    /// Words that stood as a password or a key in a line that was read, see [`crate::secret::words_of`].
    pub hidden: HashSet<String>,
}

/// Machines that commit under a name of two words.
const NO_PEOPLE: [&str; 4] = ["github actions", "github action", "web flow", "pre commit"];
/// Behind these words a single word of a name is a person: `reported by Sara`.
const SIGNALS: [&str; 7] = ["by", "to", "thanks", "thx", "cc", "credit", "credits"];

impl People {
    /// The authors of all commits that `tip` holds.
    pub fn of(repo: &Repo, tip: Oid) -> Result<People, Error> {
        let mut r = repo.reader(1 << 24)?;
        let mut seen = HashSet::from([tip]);
        let mut todo = vec![tip];
        let mut names = HashSet::new();
        while let Some(id) = todo.pop() {
            let c = repo.commit(&mut r, &id)?;
            names.insert(c.author_for_local_eyes().to_string());
            todo.extend(c.parents.iter().filter(|q| seen.insert(**q)));
        }
        Ok(People::from(names))
    }
    fn from(names: impl IntoIterator<Item = String>) -> People {
        let mut p =
            People { whole: HashMap::new(), parts: HashSet::new(), bare: HashSet::new(), hidden: HashSet::new() };
        p.add(names);
        p
    }
    pub fn add(&mut self, names: impl IntoIterator<Item = String>) {
        for name in names {
            let words: Vec<&str> = name.split(|c: char| !letter(c)).filter(|w| !w.is_empty()).collect();
            let long = || words.iter().filter(|w| w.chars().count() > 1);
            self.parts.extend(long().map(|w| w.to_string()));
            self.bare.extend(long().map(|w| words::bare(w)));
            let mut small: Vec<String> = words.iter().map(|w| words::bare(w)).collect();
            if small.len() < 2 || NO_PEOPLE.contains(&small.join(" ").as_str()) {
                continue;
            }
            for _ in 0..2 {
                let list = self.whole.entry(small[0].clone()).or_default();
                if !list.iter().any(|n| n[..] == small[1..]) {
                    list.push(small[1..].to_vec());
                    list.sort_by_key(|n| std::cmp::Reverse(n.len()));
                }
                small.rotate_right(1);
            }
        }
    }
    /// The same text without whole names, `@names` and the names in what git and GitHub write into merges.
    /// A name in another form can stay. So a page of somebody else's project shows no messages at all.
    pub fn cut(&self, s: &str) -> String {
        let mut s = s;
        if let Some(n) = s.find(" from ").filter(|_| s.starts_with("Merge pull request #")) {
            let end = s[n + 6..].find(' ').map_or(s.len(), |k| n + 6 + k);
            return format!("{}{}", &s[..n], self.cut(&s[end..]));
        }
        if s.starts_with("Merge ") {
            s = s.find(" of ").filter(|n| s[*n..].contains([':', '/'])).map_or(s, |n| &s[..n]);
        }
        self.without(s, true)
    }
    /// For lines of files: only whole names. An `@` there is code, and `by Sara` may be, too.
    pub fn cut_names(&self, s: &str) -> String {
        self.without(s, false)
    }
    fn without(&self, s: &str, message: bool) -> String {
        // The words of the text: from, to, small and without marks.
        let mut list: Vec<(usize, usize, String)> = vec![];
        let mut at = 0;
        while let Some(from) = s[at..].find(letter).map(|n| at + n) {
            at = s[from..].find(|c| !letter(c)).map_or(s.len(), |n| from + n);
            list.push((from, at, words::bare(&s[from..at])));
        }
        let mut out = String::with_capacity(s.len());
        let (mut done, mut k) = (0, 0);
        while k < list.len() {
            let (from, to, w) = &list[k];
            let near = |i: usize| {
                let gap = &s[list[i - 1].1..list[i].0];
                gap.len() <= 3 && gap.chars().all(|c| " .,-'".contains(c))
            };
            let fits = |n: &Vec<String>| {
                k + n.len() < list.len() && (1..=n.len()).all(|i| list[k + i].2 == n[i - 1] && near(k + i))
            };
            let mut end = self.whole.get(w).and_then(|all| all.iter().find(|n| fits(n))).map(|n| list[k + n.len()].1);
            let mut start = *from;
            if message && end.is_none() {
                let before = s[..*from].chars().next_back();
                if before == Some('@') && !s[..from - 1].ends_with(|c: char| letter(c) || "/`\"'".contains(c)) {
                    // `@media (` and `@Override` stand in code. In a message they are nearly always people.
                    let handle = |c: char| c.is_ascii_alphanumeric() || c == '-';
                    let far = s[*from..].find(|c| !handle(c)).map_or(s.len(), |n| from + n);
                    if far - from > 1 {
                        start = from - 1;
                        end = Some(far);
                    }
                } else if k > 0 && SIGNALS.contains(&list[k - 1].2.as_str()) && s[list[k - 1].1..*from].trim().len() < 2
                {
                    let big = s[*from..].starts_with(char::is_uppercase);
                    end = (big && self.bare.contains(w)).then_some(*to);
                }
            }
            match end {
                Some(e) => {
                    out += &s[done..start];
                    out += "[name]";
                    done = e;
                    while k < list.len() && list[k].0 < e {
                        k += 1;
                    }
                }
                None => k += 1,
            }
        }
        out + &s[done..]
    }
}
/// Marks stay with their letter, so that a name in two signs is one word, too.
fn letter(c: char) -> bool {
    c.is_alphanumeric() || matches!(c as u32, 0x300..=0x36F)
}

/// The person in a line like `Copyright (C) 2010-2026 Sara Example`. Firms and foundations are no people.
pub fn in_copyright(line: &str) -> Option<String> {
    const FIRMS: [&str; 18] = [
        "Foundation",
        "Inc",
        "Ltd",
        "LLC",
        "GmbH",
        "Project",
        "Authors",
        "Contributors",
        "Team",
        "Corporation",
        "Corp",
        "Software",
        "Company",
        "University",
        "Developers",
        "Holder",
        "Holders",
        "License",
    ];
    let rest = &line[line.find("opyright")?..];
    let year = rest.rfind(|c: char| c.is_ascii_digit())?;
    let name = rest[year + 1..].trim_start_matches([',', ' ', ':', '-']);
    let end = name.find(['<', '(', ',', '"', '*', '/', '[']).unwrap_or(name.len());
    let name = name[..end].trim().trim_start_matches("by ").trim_end_matches('.');
    let words: Vec<&str> = name.split_whitespace().collect();
    let firm = |w: &&str| FIRMS.contains(&w.trim_end_matches(['.', ',']));
    let big = words.iter().filter(|w| w.starts_with(char::is_uppercase)).count();
    ((2..=5).contains(&words.len()) && big >= 2 && !words.iter().any(firm)).then(|| name.to_string())
}

/// The mail addresses of a text, without the sign in the middle: first the name, then the place.
pub fn addresses(text: &[u8], give: &mut impl FnMut(&[u8])) {
    let name = |b: &u8| b.is_ascii_alphanumeric() || b"._%+-".contains(b);
    let place = |b: &u8| b.is_ascii_alphanumeric() || b".-".contains(b);
    let mut from = 0;
    while let Some(at) = text[from..].iter().position(|b| *b == b'@').map(|n| from + n) {
        let start = text[from..at].iter().rposition(|b| !name(b)).map_or(from, |n| from + n + 1);
        let end = text[at + 1..].iter().position(|b| !place(b)).map_or(text.len(), |n| at + 1 + n);
        // `a@b` without a dot is code: a decorator, a package, a version.
        let site = &text[at + 1..end];
        let last = site.rsplit(|b| *b == b'.').next().unwrap_or(b"");
        if start < at && last.len() < site.len() && last.len() > 1 && last.iter().all(u8::is_ascii_alphabetic) {
            give(&text[start..at]);
            give(site);
        }
        from = end.max(at + 1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn addresses_are_found() {
        let of = |s: &str| {
            let mut all = vec![];
            addresses(s.as_bytes(), &mut |a| all.push(String::from_utf8_lossy(a).into_owned()));
            all.join(" ")
        };
        assert_eq!(of("by <sexample@site.example>, x"), "sexample site.example");
        assert_eq!(of("a.b+c@x.y.example;d@z.example"), "a.b+c x.y.example d z.example");
        for no in ["@media", "react@18.2.0", "a @b.example", "git@host:x", "@", "x@", "y@example.", ""] {
            assert_eq!(of(no), "", "{no}");
        }
    }
    use super::*;
    #[test]
    fn people_are_cut_out() {
        let p =
            People::from(["Sara Example".to_string(), "Omar T. Muster".into(), "bot".into(), "GitHub Actions".into()]);
        for (a, b) in [
            ("Thanks to Sara Example, it works", "Thanks to [name], it works"),
            ("Merge pull request #12 from omart/fix-it", "Merge pull request #12"),
            ("Merge branch 'fix' of https://example.org/omart/x", "Merge branch 'fix'"),
            ("Merge branch 'part of it'", "Merge branch 'part of it'"),
            ("Fix it, reported by @omart (#3)", "Fix it, reported by [name] (#3)"),
            ("Omar T. Muster: add bot", "[name]: add bot"),
            ("Update package @scope/name", "Update package [name]/name"),
            ("mail me@example", "mail me@example"),
            ("Saraband Examples", "Saraband Examples"),
            ("SARA EXAMPLE was right", "[name] was right"),
            ("Example, Sara: patch", "[name]: patch"),
            ("patch by S\u{e1}ra Ex\u{e4}mple", "patch by [name]"),
            ("patch by Sa\u{301}ra Example", "patch by [name]"),
            ("Fix typo, reported by Sara", "Fix typo, reported by [name]"),
            ("[Sara Example] fix", "[[name]] fix"),
            ("Thanks, Omar!", "Thanks, [name]!"),
            ("An example of what sara does", "An example of what sara does"),
            ("Update GitHub Actions", "Update GitHub Actions"),
            ("كلمة جديدة", "كلمة جديدة"),
        ] {
            assert_eq!(p.cut(a), b);
        }
        assert_eq!(p.cut_names("# (c) 2010 Sara Example @x"), "# (c) 2010 [name] @x");
        assert_eq!(in_copyright("# Copyright (C) 2010-2026 Sara Example").as_deref(), Some("Sara Example"));
        assert_eq!(in_copyright("Copyright 2026 Sara van Muster <s@x.example>").as_deref(), Some("Sara van Muster"));
        for no in [
            "Copyright (C) 1991, 1999 Free Software Foundation, Inc.",
            "copyright = u'2013'",
            "Copyright 2020 The X Authors",
        ] {
            assert_eq!(in_copyright(no), None);
        }
        assert!(p.parts.contains("Example") && !p.parts.contains("T"));
    }
}
