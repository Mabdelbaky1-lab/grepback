//! The first half of the work: which versions of files came and went with each change of the main line.
//!
//! **Which history?** A history with branches has no single order. Grepback follows the *main line*: from the newest
//! commit always to the first parent. That is what the project itself looked like, day by day; a merged branch arrives
//! as one step, on the day of its merge. So "how often is this word there" has one exact answer at every step.

use crate::skip::{in_order, Left, Reason, Skip};
use crate::{each, Error, Progress};
use grepback_git::object::Items;
use grepback_git::refs::Repo;
use grepback_git::store::Reader;
use grepback_git::{Commit, Oid, Place};
use std::collections::{HashMap, HashSet};

/// One step of the main line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub id: Oid,
    /// When it came into the history, seconds since 1970.
    pub date: i64,
    /// A merge of a branch.
    pub merge: bool,
    pub title: String,
}

/// Steps, oldest first, with the folder before and after each of them. `None`: there was nothing.
pub struct Line {
    pub steps: Vec<Step>,
    pub trees: Vec<(Option<Oid>, Oid)>,
    /// Older steps exist, but not on this computer.
    pub cut: bool,
}

/// From `tip` back to the beginning, or to the first step for which `known` says yes. That step is given back, too.
pub fn main_line(repo: &Repo, tip: Oid, mut known: impl FnMut(&Oid) -> bool) -> Result<(Line, Option<Oid>), Error> {
    let mut r = repo.reader(1 << 22)?;
    let mut line = Line { steps: vec![], trees: vec![], cut: false };
    let mut here = Some(tip);
    let mut stop = None;
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = here {
        if known(&id) {
            if let Some(first) = line.trees.last_mut() {
                first.0 = Some(repo.commit(&mut r, &id)?.tree);
            }
            stop = Some(id);
            break;
        }
        let Commit { tree, parents, committed, title, .. } = repo.commit(&mut r, &id)?;
        line.cut = repo.shallow.contains(&id);
        here = parents.first().copied();
        line.steps.push(Step { id, date: committed, merge: parents.len() > 1, title });
        if let Some(next) = line.trees.last_mut() {
            next.0 = Some(tree);
        }
        line.trees.push((None, tree));
        if !seen.insert(id) {
            return Err(Error::Damaged("a history that goes in a circle".into()));
        }
    }
    line.steps.reverse();
    line.trees.reverse();
    Ok((line, stop))
}

/// Every commit of every branch that was merged into `tip`, by day. Without `merges` those are left out, like in
/// `git log -S`: nearly always they only bring what other commits wrote. But a person can write into a merge, too, so who
/// wants to say "never" has to look at them, each compared with its first parent. `None`: more commits than `most`.
pub fn all_commits(repo: &Repo, tip: Oid, merges: bool, most: usize) -> Result<Option<Line>, Error> {
    Ok(commits_from(repo, &[tip], &HashSet::new(), merges, most)?.map(|x| x.0))
}
/// Commits, and from which of several ends each of them was reached first.
pub type Reached = (Line, HashMap<Oid, usize>);
/// The commits that can be reached from these ones, without those that are `known`. The second answer: from which of
/// `tips` each of them was reached first.
pub fn commits_from(
    repo: &Repo,
    tips: &[Oid],
    known: &HashSet<Oid>,
    merges: bool,
    most: usize,
) -> Result<Option<Reached>, Error> {
    let mut r = repo.reader(1 << 24)?;
    let mut seen: HashMap<Oid, Option<Oid>> = HashMap::new();
    let mut from: HashMap<Oid, usize> = HashMap::new();
    let mut list = vec![];
    for (n, tip) in tips.iter().enumerate() {
        let mut todo = vec![];
        if !known.contains(tip) && seen.insert(*tip, None).is_none() {
            todo.push(*tip);
        }
        while let Some(id) = todo.pop() {
            if seen.len() > most {
                return Ok(None);
            }
            let c = repo.commit(&mut r, &id)?;
            seen.insert(id, Some(c.tree));
            from.insert(id, n);
            for &q in &c.parents {
                if !known.contains(&q) {
                    seen.entry(q).or_insert_with(|| {
                        todo.push(q);
                        None
                    });
                }
            }
            let merge = c.parents.len() > 1;
            if merges || !merge {
                let step = Step { id, date: c.committed, merge, title: c.title };
                list.push((step, c.parents.first().copied(), c.tree));
            }
        }
    }
    list.sort_by_key(|x| x.0.date);
    let mut line = Line { steps: vec![], trees: vec![], cut: !repo.shallow.is_empty() };
    for (step, parent, tree) in list {
        let before = match parent {
            Some(q) if known.contains(&q) => Some(repo.commit(&mut r, &q)?.tree),
            q => q.and_then(|q| seen.get(&q).copied().flatten()),
        };
        line.steps.push(step);
        line.trees.push((before, tree));
    }
    Ok(Some((line, from)))
}
/// The full names of all branches and versions of this repository with their commits, branches of its own first. Not what
/// git keeps beside them (notes, the stash, replaced objects). `false`: a commit of them is not on this computer.
pub fn branches(repo: &Repo) -> Result<(Vec<(String, Oid)>, bool), Error> {
    const NOT: [&str; 5] = ["refs/replace/", "refs/notes/", "refs/stash", "refs/bisect/", "refs/original/"];
    let mut refs = repo.refs();
    refs.retain(|r| !NOT.iter().any(|n| r.0.starts_with(n)));
    refs.sort_by_key(|r| KINDS.iter().position(|o| r.0.starts_with(o)).unwrap_or(KINDS.len()));
    let mut r = repo.reader(1 << 22)?;
    let mut whole = true;
    refs.retain_mut(|(_, id)| match repo.peel(&mut r, *id) {
        Ok(commit) => {
            *id = commit;
            true
        }
        // A tag can name a file or a folder. That is no version.
        Err(grepback_git::Error::NotFound(_)) => false,
        Err(_) => {
            whole = false;
            false
        }
    });
    Ok((refs, whole))
}
const KINDS: [&str; 3] = ["refs/heads/", "refs/remotes/", "refs/tags/"];
/// The name as people write it, when it names the same commit.
pub fn short_name(repo: &Repo, name: &str, id: Oid) -> String {
    let short = KINDS.iter().find_map(|k| name.strip_prefix(k)).unwrap_or(name);
    let same = repo.resolve(short).is_ok_and(|x| x == id);
    if same { short } else { name }.to_string()
}

/// With step `step` this version of a file came (`n` > 0) or went (`n` < 0).
#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub blob: Place,
    pub step: u32,
    pub n: i32,
    pub path: u32,
}

#[derive(Default)]
pub struct Walked {
    pub events: Vec<Event>,
    pub paths: Vec<String>,
    /// Left out because of the name.
    pub left: Vec<Left>,
}

impl Walked {
    /// Takes these files out.
    pub fn without(&mut self, out: &std::collections::HashSet<String>) {
        if !out.is_empty() {
            let bad: Vec<bool> = self.paths.iter().map(|p| out.contains(p)).collect();
            self.events.retain(|e| !bad[e.path as usize]);
        }
    }
}

/// The name of a file as text. git knows names only as bytes, and two different names must stay different: a byte that is
/// no letter becomes `\xFF`. To keep that clear, a name in which `\x` stands already gets two of these strokes.
/// [`bytes_of`] is the way back.
pub fn name_of(path: &[u8]) -> String {
    match std::str::from_utf8(path) {
        Ok(s) if !s.contains("\\x") => s.to_string(),
        _ => {
            let mut out = String::new();
            for part in path.utf8_chunks() {
                out += &part.valid().replace('\\', "\\\\");
                part.invalid().iter().for_each(|b| out += &format!("\\x{b:02X}"));
            }
            out
        }
    }
}
/// The bytes of a name that [`name_of`] made.
pub fn bytes_of(name: &str) -> Vec<u8> {
    let b = name.as_bytes();
    if !name.contains("\\x") {
        return b.to_vec();
    }
    let mut out = vec![];
    let mut k = 0;
    while k < b.len() {
        let hex = name.get(k + 2..k + 4).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[k], b.get(k + 1), hex) {
            (b'\\', Some(b'x'), Some(x)) => {
                out.push(x);
                k += 4;
            }
            (b'\\', Some(b'\\'), _) => {
                out.push(b'\\');
                k += 2;
            }
            _ => {
                out.push(b[k]);
                k += 1;
            }
        }
    }
    out
}

/// Which part of the project is counted: only what lies below `only` (empty: everything), and nothing below `not`.
/// What lies below `not` is named with the reason [`Reason::Asked`].
#[derive(Clone, Copy, Default)]
pub struct Area<'a> {
    pub only: &'a [String],
    pub not: &'a [String],
}
impl<'a> Area<'a> {
    pub fn only(only: &'a [String]) -> Area<'a> {
        Area { only, not: &[] }
    }
}

/// The paths that are asked for. Every question is answered by looking up names, however many there are.
struct Only {
    paths: HashSet<Vec<u8>>,
    /// All folders above them, each with `/` at the end.
    above: HashSet<Vec<u8>>,
}
impl Only {
    fn new(only: &[String]) -> Option<Only> {
        let mut o = Only { paths: HashSet::new(), above: HashSet::new() };
        for path in only {
            let path = bytes_of(path.trim_end_matches('/'));
            let ends = path.iter().enumerate().filter(|x| *x.1 == b'/').map(|x| x.0 + 1);
            o.above.extend(ends.map(|k| path[..k].to_vec()));
            o.paths.insert(path);
        }
        (!only.is_empty()).then_some(o)
    }
    /// Is this path, or something below it, asked for? A folder ends with `/`.
    fn has(&self, path: &[u8]) -> bool {
        let ends = path.iter().enumerate().filter(|x| *x.1 == b'/').map(|x| x.0);
        self.above.contains(path) || ends.chain([path.len()]).any(|k| self.paths.contains(&path[..k]))
    }
}

/// Compares the folders of neighbouring steps. Folders with the same name (hash) are the same and are not opened.
pub fn walk(repo: &Repo, line: &Line, skip: Skip, area: Area, p: &Progress) -> Result<Walked, Error> {
    // Neighbours share most folders, so each thread gets a long piece of the line.
    let together = (line.trees.len() / (8 * p.threads)).clamp(32, 4096);
    let parts = line.trees.len().div_ceil(together);
    p.start("reading the changes", parts);
    let (only, not) = (Only::new(area.only), Only::new(area.not));
    // Folders are remembered by each thread for itself. All together they get no more than a quarter of a gigabyte (and the
    // same again for those that are about to be forgotten).
    let cache = ((256 << 20) / p.threads.min(parts).max(1)).clamp(8 << 20, 48 << 20);
    let results = each(p, parts, |todo| {
        let mut w = Walker {
            r: repo.reader(cache)?,
            skip,
            only: only.as_ref(),
            not: not.as_ref(),
            items: 0,
            step: 0,
            path: vec![],
            events: vec![],
            paths: vec![],
            numbers: HashMap::new(),
            left: HashMap::new(),
        };
        while let Some(part) = todo.next() {
            for k in part * together..((part + 1) * together).min(line.trees.len()) {
                w.step = k as u32;
                w.items = 0;
                w.folder(line.trees[k].0, Some(line.trees[k].1), false)?;
            }
        }
        Ok((w.events, w.paths, w.left))
    })?;
    // Each thread has its own numbers for paths. Here they become common ones.
    let mut all = Walked::default();
    let mut numbers: HashMap<String, u32> = HashMap::new();
    let mut left = vec![];
    for (events, paths, out) in results {
        let map: Vec<u32> = paths
            .into_iter()
            .map(|path| {
                let next = numbers.len() as u32;
                *numbers.entry(path).or_insert_with_key(|path| {
                    all.paths.push(path.clone());
                    next
                })
            })
            .collect();
        all.events.extend(events.into_iter().map(|e| Event { path: map[e.path as usize], ..e }));
        left.extend(out.into_iter().map(|((path, reason), hits)| Left { path, reason, hits }));
    }
    all.left = in_order(left);
    Ok(all)
}

/// git itself stops at 2,048 folders inside each other (`core.maxTreeDepth`).
const DEEPEST: usize = 2048;
const ENDLESS: &str = "folders inside folders without end";
const MOST: usize = 20_000_000;

struct Walker<'a> {
    /// Files and folders that were looked at in this step.
    items: usize,
    r: Reader<'a>,
    skip: Skip,
    only: Option<&'a Only>,
    not: Option<&'a Only>,
    step: u32,
    path: Vec<u8>,
    events: Vec<Event>,
    paths: Vec<String>,
    numbers: HashMap<Vec<u8>, u32>,
    left: HashMap<(String, Reason), Vec<(u32, i32)>>,
}

type Line1<'a> = Option<grepback_git::object::Item<'a>>;

impl Walker<'_> {
    /// `quiet`: this folder is left out already, only its files are counted for the list of files that were left out.
    fn folder(&mut self, old: Option<Oid>, new: Option<Oid>, quiet: bool) -> Result<(), Error> {
        if old == new {
            return Ok(());
        }
        if self.path.iter().filter(|&&b| b == b'/').count() > DEEPEST {
            return Err(Error::Damaged(ENDLESS.into()));
        }
        let (a, b) = (
            old.map(|id| self.r.tree(&id)).transpose()?.unwrap_or_default(),
            new.map(|id| self.r.tree(&id)).transpose()?.unwrap_or_default(),
        );
        let kind = self.r.store.kind;
        let (mut a, mut b) = (Items { rest: &a, kind }, Items { rest: &b, kind });
        let (mut x, mut y) = (a.next().transpose()?, b.next().transpose()?);
        // Both lists are in the same order. If a strange program wrote them in another order, a file that stayed
        // looks like one that went and came: the counts are the same.
        while x.is_some() || y.is_some() {
            let order = match (&x, &y) {
                (Some(x), Some(y)) => by_name(x, y),
                (Some(_), None) => std::cmp::Ordering::Less,
                _ => std::cmp::Ordering::Greater,
            };
            if order.is_eq() && x.map(|i| (i.id, i.mode)) != y.map(|i| (i.id, i.mode)) || order.is_ne() {
                let old = if order.is_le() { x } else { None };
                let new = if order.is_ge() { y } else { None };
                self.item(old, new, quiet)?;
            }
            if order.is_le() {
                x = a.next().transpose()?;
            }
            if order.is_ge() {
                y = b.next().transpose()?;
            }
        }
        Ok(())
    }
    fn item(&mut self, old: Line1, new: Line1, quiet: bool) -> Result<(), Error> {
        self.one_more()?;
        let Some(name) = new.or(old).map(|i| i.name) else { return Ok(()) };
        let before = self.path.len();
        self.path.extend_from_slice(name);
        let folders = [old, new].map(|i| i.filter(|i| i.is_folder()).map(|i| i.id));
        if folders != [None, None] {
            self.path.push(b'/');
            if self.wanted() {
                let out = if quiet { None } else { self.asked().or(self.skip.folder(name)) };
                if let Some(reason) = out {
                    // One line for the whole folder. Its files are only counted.
                    let mut files = 0;
                    for (id, sign) in [(folders[0], -1), (folders[1], 1)] {
                        if folders[0] != folders[1] {
                            files += sign * id.map_or(Ok(0), |id| self.count(id))?;
                        }
                    }
                    self.leave(reason, files);
                } else {
                    self.folder(folders[0], folders[1], quiet)?;
                }
            }
            self.path.truncate(before + name.len());
        }
        let files = [old, new].map(|i| i.filter(|i| i.is_file()).map(|i| i.id));
        if files[0] != files[1] && self.wanted() {
            if let Some(reason) = self.asked().or(self.skip.file(name)) {
                self.leave(reason, files[1].is_some() as i32 - files[0].is_some() as i32);
            } else {
                let path = self.number();
                for (id, n) in [(files[0], -1), (files[1], 1)] {
                    let Some(id) = id else { continue };
                    match self.r.store.find(&id) {
                        Some(blob) => self.events.push(Event { blob, step: self.step, n, path }),
                        None if self.r.store.partial && !self.skip.has(Reason::Missing) => {
                            return Err(Error::Partial(name_of(&self.path)))
                        }
                        None if self.skip.has(Reason::Missing) => self.leave(Reason::Missing, n),
                        None => return Err(grepback_git::Error::Missing(id, self.r.store.kind).into()),
                    }
                }
            }
        }
        self.path.truncate(before);
        Ok(())
    }
    fn wanted(&self) -> bool {
        self.only.is_none_or(|o| o.has(&self.path))
    }
    /// Did somebody name this path, to leave it out? The folders above it were looked at before.
    fn asked(&self) -> Option<Reason> {
        let path = self.path.strip_suffix(b"/").unwrap_or(&self.path);
        self.not.is_some_and(|n| n.paths.contains(path)).then_some(Reason::Asked)
    }
    fn leave(&mut self, reason: Reason, now: i32) {
        let path = name_of(&self.path);
        self.left.entry((path, reason)).or_default().push((self.step, now));
    }
    fn count(&mut self, id: Oid) -> Result<i32, Error> {
        let mut todo = vec![(id, 0)];
        let mut n = 0;
        while let Some((id, depth)) = todo.pop() {
            let data = self.r.tree(&id)?;
            for i in (Items { rest: &data, kind: self.r.store.kind }) {
                let i = i?;
                n += i.is_file() as i32;
                self.one_more()?;
                if i.is_folder() {
                    if depth == DEEPEST {
                        return Err(Error::Damaged(ENDLESS.into()));
                    }
                    todo.push((i.id, depth + 1));
                }
            }
        }
        Ok(n)
    }
    /// A few small folders that name each other ten times can stand for more files than there are atoms.
    fn one_more(&mut self) -> Result<(), Error> {
        self.items += 1;
        if self.items > MOST {
            return Err(Error::Damaged("one change with more than 20 million files".into()));
        }
        Ok(())
    }
    fn number(&mut self) -> u32 {
        if let Some(n) = self.numbers.get(&self.path) {
            return *n;
        }
        let n = self.paths.len() as u32;
        self.paths.push(name_of(&self.path));
        self.numbers.insert(self.path.clone(), n);
        n
    }
}

/// git's order of names: a folder is compared as if its name ended with `/`.
fn by_name(x: &grepback_git::object::Item, y: &grepback_git::object::Item) -> std::cmp::Ordering {
    let end = |i: &grepback_git::object::Item| if i.is_folder() { b'/' } else { 0 };
    let n = x.name.len().min(y.name.len());
    x.name[..n].cmp(&y.name[..n]).then_with(|| {
        // The same name as a file and as a folder: two different things with the same words. Kept apart.
        let a = x.name.get(n).copied().unwrap_or(end(x));
        let b = y.name.get(n).copied().unwrap_or(end(y));
        a.cmp(&b).then(x.name.len().cmp(&y.name.len()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn different_names_stay_different() {
        let names: [&[u8]; 9] = [
            b"a/b.txt",
            b"x\xFF",
            b"x\xFE",
            b"x\\xFF",
            b"x\\\xFF",
            b"a\\b",
            b"a\\\\xAB",
            "\u{643}\u{644}".as_bytes(),
            b"\\x",
        ];
        let mut seen = HashSet::new();
        for n in names {
            let text = name_of(n);
            assert_eq!(bytes_of(&text), n, "{text}");
            assert!(seen.insert(text));
        }
        assert_eq!(name_of(b"x\xFF"), "x\\xFF");
    }
    #[test]
    fn only_these_paths() {
        let o = Only::new(&["src/a".into(), "b.txt".into(), "c/".into()]).unwrap();
        for yes in ["src/", "src/a", "src/a/", "src/a/x/y", "b.txt", "c/", "c/d"] {
            assert!(o.has(yes.as_bytes()), "{yes}");
        }
        for no in ["src/ab", "src/b", "sr/", "b.txt2", "b", "x/b.txt", "cc/"] {
            assert!(!o.has(no.as_bytes()), "{no}");
        }
        assert!(Only::new(&[]).is_none());
    }
}
