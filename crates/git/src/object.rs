//! What stands inside commits and folders ("trees").

use crate::{damaged, Oid, OidKind, Result};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Commit,
    Tree,
    Blob,
    Tag,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Commit => "commit",
            Kind::Tree => "tree",
            Kind::Blob => "blob",
            Kind::Tag => "tag",
        }
    }
    pub fn from_name(s: &[u8]) -> Option<Kind> {
        [Kind::Commit, Kind::Tree, Kind::Blob, Kind::Tag].into_iter().find(|k| k.name().as_bytes() == s)
    }
}

/// A change. The names of people stay in `raw_author` and `raw_people`, and nobody reads them by accident.
#[derive(Clone, Debug, Default)]
pub struct Commit {
    pub tree: Oid,
    pub parents: Vec<Oid>,
    /// Seconds since 1970, when the change was written.
    pub written: i64,
    /// Seconds since 1970, when it came into this history.
    pub committed: i64,
    /// The first paragraph of the message in one line.
    pub title: String,
    pub message: String,
    raw_author: String,
    raw_people: Vec<(String, String)>,
}
impl Commit {
    pub fn parse(data: &[u8], kind: OidKind) -> Result<Commit> {
        let mut c = Commit::default();
        let (mut tree, mut latin, mut rest) = (None, false, data);
        let mut dates = (None, None);
        loop {
            let n = rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
            let line = &rest[..n];
            rest = rest.get(n + 1..).unwrap_or(&[]);
            if line.is_empty() {
                break;
            }
            let (key, value) = match line.iter().position(|&b| b == b' ') {
                Some(k) => (&line[..k], &line[k + 1..]),
                None => (line, &line[line.len()..]),
            };
            let id = || std::str::from_utf8(value).ok().and_then(|s| Oid::from_hex(s, kind));
            match key {
                b"tree" if tree.is_none() => tree = id(),
                b"parent" => match id() {
                    Some(p) => c.parents.push(p),
                    None => return damaged("a commit names a parent that is no object name"),
                },
                b"author" => {
                    dates.0 = seconds(value);
                    let end = value.iter().position(|&b| b == b'<').unwrap_or(value.len());
                    c.raw_author = text(&value[..end], false).trim().to_string();
                    c.raw_people.push(person(value));
                }
                b"committer" => {
                    dates.1 = seconds(value);
                    c.raw_people.push(person(value));
                }
                b"encoding" => {
                    latin = value.eq_ignore_ascii_case(b"iso-8859-1") || value.eq_ignore_ascii_case(b"latin1")
                }
                _ => {}
            }
        }
        let Some(tree) = tree else { return damaged("a commit has no tree") };
        c.tree = tree;
        c.committed = dates.1.or(dates.0).unwrap_or(0);
        c.written = dates.0.unwrap_or(c.committed);
        c.message = text(rest, latin).trim().to_string();
        let first: Vec<&str> = c.message.lines().take_while(|l| !l.trim().is_empty()).map(str::trim).collect();
        c.title = first.join(" ");
        Ok(c)
    }
    /// The name of the author, without the e-mail address. Only for the person at this computer.
    pub fn author_for_local_eyes(&self) -> &str {
        &self.raw_author
    }
    /// Who wrote the change and who brought it in: the name, and what stands before the `@` in the address. Only to know
    /// which words not to show.
    pub fn people_for_local_eyes(&self) -> &[(String, String)] {
        &self.raw_people
    }
}
/// `Name <account@site.example> 1700000000 +0300`: the name and the account.
fn person(line: &[u8]) -> (String, String) {
    let end = line.iter().position(|&b| b == b'<').unwrap_or(line.len());
    let mail = line.get(end + 1..).unwrap_or(&[]);
    let at = mail.iter().position(|&b| b == b'@').unwrap_or(0);
    (text(&line[..end], false).trim().to_string(), text(&mail[..at], false))
}
fn text(b: &[u8], latin: bool) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) if latin => b.iter().map(|&b| b as char).collect(),
        Err(_) => String::from_utf8_lossy(b).into_owned(),
    }
}
/// `Name <address> 1700000000 +0300`: only the number.
fn seconds(line: &[u8]) -> Option<i64> {
    let from = line.iter().rposition(|&b| b == b'>')? + 1;
    let s = std::str::from_utf8(&line[from..]).ok()?;
    // Some old commits carry impossible numbers. Everything outside the years 1 to 9999 is no date.
    s.split_whitespace().next()?.parse::<i64>().ok().filter(|t| (-62_135_596_800..=253_402_300_799).contains(t))
}

/// One line of a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item<'a> {
    pub mode: u32,
    pub name: &'a [u8],
    pub id: Oid,
}
impl Item<'_> {
    pub fn is_folder(&self) -> bool {
        self.mode & 0o170000 == 0o040000
    }
    /// A normal file. Links and other repositories inside this one are none.
    pub fn is_file(&self) -> bool {
        self.mode & 0o170000 == 0o100000
    }
}

/// Reads a folder line by line. A line that makes no sense ends it with an error.
pub struct Items<'a> {
    pub rest: &'a [u8],
    pub kind: OidKind,
}
impl<'a> Iterator for Items<'a> {
    type Item = Result<Item<'a>>;
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let (mut mode, mut i) = (0u32, 0);
        let b = self.rest;
        let ok = loop {
            match b.get(i) {
                Some(&c @ b'0'..=b'7') if i < 7 => mode = mode << 3 | (c - b'0') as u32,
                Some(b' ') if i > 0 => break true,
                _ => break false,
            }
            i += 1;
        };
        let name = i + 1;
        let end = if ok { b[name..].iter().position(|&c| c == 0).map(|n| name + n) } else { None };
        let h = self.kind.bytes();
        match end {
            Some(end) if end > name && end + 1 + h <= b.len() => {
                self.rest = &b[end + 1 + h..];
                Some(Ok(Item { mode, name: &b[name..end], id: Oid::new(&b[end + 1..end + 1 + h]) }))
            }
            _ => {
                self.rest = &[];
                Some(damaged("a folder has a line that git does not write"))
            }
        }
    }
}
