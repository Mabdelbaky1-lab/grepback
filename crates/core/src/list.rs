//! The whole list of a repository: finds it, makes it, keeps it up to date.
//!
//! It lies in `.git/grepback/`. When `.git` cannot be written to, or the repository lies as a plain folder inside another
//! project (then a stranger can have filled it), it lies in the cache of the user. It holds nothing that is not in the
//! repository, and can be deleted at any time.
//!
//! **Nothing of somebody else is ever touched.** Files are only made under names that nobody can guess and that are not
//! there yet ([`index::new_file`]), never in a folder that is a link; and only files are deleted that carry a name that
//! [`save`] gives *and* begin like a list.
//!
//! The main line is covered by several files, each for a piece of it. A small text file says which pieces make up which
//! branch. When the branch grows, a small piece is added. When the branch was changed (rebase, another branch), the
//! pieces are used up to the last common step.

use crate::count::{Task, Way, Work};
use crate::index::{self, About, Segment};
use crate::skip::{in_order, Left, Reason, Skip};
use crate::stay::{by_content, can_be_cut, count_stays};
use crate::walk::{main_line, walk, Area, Step};
use crate::{day, Error, Progress};
use grepback_git::check::crc32;
use grepback_git::hash::sha1;
use grepback_git::refs::Repo;
use grepback_git::Oid;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Which list is wanted.
#[derive(Clone, Debug, Default)]
pub struct Wish {
    /// A branch, tag or commit. Empty: `HEAD`.
    pub tip: String,
    pub skip: Skip,
    /// Only files below these paths.
    pub only: Vec<String>,
    /// Not the files below these paths. They are named with the reason [`Reason::Asked`].
    pub not: Vec<String>,
    /// Compare the content of every object with its name.
    pub prove: bool,
    /// Make everything again.
    pub fresh: bool,
    /// Another place for the list.
    pub place: Option<PathBuf>,
    pub way: Option<Way>,
}

pub struct List {
    pub repo: Repo,
    /// The pieces and how many of their steps belong to this branch.
    pub pieces: Vec<(Segment, usize)>,
    pub tip: Oid,
    pub folder: PathBuf,
    pub skip: Skip,
    pub only: Vec<String>,
    pub not: Vec<String>,
    /// What had to be done before the first question. `None`: the list was up to date.
    pub made: Option<Made>,
}
#[derive(Clone, Copy, Debug)]
pub struct Made {
    pub steps: usize,
    pub time: Duration,
    /// Finding the steps, comparing the folders, counting, writing.
    pub stages: [Duration; 4],
    pub work: Work,
}

/// One branch in the text file: the rules, the tip, the pieces.
struct View {
    rules: String,
    tip: String,
    pieces: Vec<(String, usize)>,
}
const VIEWS: &str = "branches 1";
const KEPT: usize = 8;

impl List {
    pub fn open(from: &Path, wish: &Wish, p: &Progress) -> Result<List, Error> {
        let start = Instant::now();
        let repo = Repo::discover(from)?;
        let tip = repo.resolve(if wish.tip.is_empty() { "HEAD" } else { &wish.tip })?;
        let folder = place(&repo, wish.place.as_deref())?;
        let about =
            About { kind: repo.kind, skip: wish.skip, only: wish.only.clone(), not: wish.not.clone(), cut: false };
        let rules = rules(&about, &repo);
        let whole = |repo, pieces, folder, made| {
            let Wish { skip, only, not, .. } = wish.clone();
            List { repo, pieces, tip, folder, skip, only, not, made }
        };
        // `prove` compares the objects while they are read, so everything has to be read again.
        let mut views = if wish.fresh || wish.prove { vec![] } else { read_views(&folder) };

        // Up to date?
        if let Some(k) = views.iter().position(|v| v.rules == rules && v.tip == tip.hex(repo.kind)) {
            if let Some(pieces) = open_pieces(&folder, &views[k]).filter(|p| fits(&repo, p, tip)) {
                return Ok(whole(repo, pieces, folder, None));
            }
            views.remove(k);
        }
        // The best list with the same rules: the one that shares most steps with this branch.
        let mut known: HashMap<Oid, (usize, usize)> = HashMap::new();
        let mut open: Vec<Vec<(Segment, usize)>> = vec![];
        for v in views.iter().filter(|v| v.rules == rules) {
            let Some(pieces) = open_pieces(&folder, v) else { continue };
            let mut at = 0;
            for (s, keep) in &pieces {
                for k in 0..*keep {
                    at += 1;
                    known.entry(s.id(k)).or_insert((open.len(), at));
                }
            }
            open.push(pieces);
        }
        let (line, stop) = main_line(&repo, tip, |id| known.contains_key(id))?;
        let mut pieces = vec![];
        if let Some((view, steps)) = stop.and_then(|id| known.get(&id).copied()) {
            let mut left = steps;
            for (s, keep) in open.swap_remove(view) {
                if left > 0 {
                    pieces.push((s, keep.min(left)));
                    left -= keep.min(left);
                }
            }
        }
        // Files that are left out when the new piece begins. When nobody can say it, everything is made again.
        if pieces.iter().any(|(s, keep)| *keep < s.steps() && !can_be_cut(&s.left, *keep)) {
            return List::open(from, &Wish { fresh: true, ..wish.clone() }, p);
        }
        let stays = open_now(&pieces);
        let found = start.elapsed();
        let mut made = None;
        if !line.steps.is_empty() {
            let walked = walk(&repo, &line, wish.skip, Area { only: &wish.only, not: &wish.not }, p)?;
            let walk_done = start.elapsed();
            let way = wish.way.unwrap_or(Way::Differences);
            let task = Task { way, prove: wish.prove, ..Task::new(wish.skip) };
            let (counted, again) = count_stays(repo.store()?, walked, &stays, task, p)?;
            if again && !pieces.is_empty() {
                return List::open(from, &Wish { fresh: true, ..wish.clone() }, p);
            }
            let count_done = start.elapsed();
            let about = About { cut: line.cut, ..about };
            let path = save(&folder, |to| index::write(to, &counted, &line.steps, &about, p))?;
            let time = start.elapsed();
            let stages = [found, walk_done - found, count_done - walk_done, time - count_done];
            made = Some(Made { steps: line.steps.len(), time, stages, work: counted.work });
            pieces.push((Segment::open(&path)?, line.steps.len()));
        }
        // Small pieces are joined, so that a question never has to look into many files.
        while let [.., (a, ka), (b, kb)] = &pieces[..] {
            if a.size > 4 * b.size && pieces.len() < 12 {
                break;
            }
            let path = save(&folder, |to| index::join(to, &[(a, *ka), (b, *kb)]))?;
            let steps = ka + kb;
            pieces.truncate(pieces.len() - 2);
            pieces.push((Segment::open(&path)?, steps));
        }
        let name = |s: &Segment| s.path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let list = pieces.iter().map(|(s, keep)| (name(s), *keep)).collect();
        views.insert(0, View { rules, tip: tip.hex(repo.kind), pieces: list });
        views.truncate(KEPT);
        drop(open);
        write_views(&folder, &views)?;
        Ok(whole(repo, pieces, folder, made))
    }

    /// The part of the project that is counted.
    pub fn area(&self) -> Area<'_> {
        Area { only: &self.only, not: &self.not }
    }
    pub fn steps(&self) -> usize {
        self.pieces.iter().map(|p| p.1).sum()
    }
    /// The piece that holds a step, and its number there.
    fn at(&self, mut step: usize) -> (&Segment, usize) {
        for (s, keep) in &self.pieces {
            if step < *keep {
                return (s, step);
            }
            step -= keep;
        }
        unreachable!("a step behind the end of the list")
    }
    pub fn step(&self, step: usize) -> Step {
        let (s, k) = self.at(step);
        s.step(k)
    }
    pub fn id(&self, step: usize) -> Oid {
        let (s, k) = self.at(step);
        s.id(k)
    }
    /// The day of each step. Clocks of computers go wrong, so a step can seem older than the one before it.
    /// The longest row of days that never falls is believed; each other step gets the day of the one before it.
    /// Nothing can have been changed after today: see [`List::from_the_future`].
    pub fn dates(&self) -> Vec<i64> {
        let raw = self.pieces.iter().flat_map(|(s, keep)| (0..*keep).map(|k| s.date(k))).collect();
        let now = day::now();
        never_falling(raw).into_iter().map(|d| d.min(now)).collect()
    }
    /// So many steps at the end carry a day that has not come yet. They count as made now.
    pub fn from_the_future(&self) -> usize {
        let late = day::now() + day::DAY;
        let raw = self.pieces.iter().flat_map(|(s, keep)| (0..*keep).map(|k| s.date(k))).collect();
        never_falling(raw).into_iter().filter(|d| *d > late).count()
    }
    /// Older steps exist, but not on this computer.
    pub fn cut(&self) -> bool {
        self.pieces.first().is_some_and(|p| p.0.about.cut)
    }
    pub fn left(&self) -> Vec<Left> {
        let mut base = 0;
        let mut all = vec![];
        for (s, keep) in &self.pieces {
            all.extend(s.left_until(*keep).map(|mut l| {
                l.hits.iter_mut().for_each(|h| h.0 += base);
                l
            }));
            base += *keep as u32;
        }
        in_order(all)
    }
    /// Paths of [`Wish::not`] that name nothing: no change ever held them, or they lie in a folder that is left out for
    /// another reason. Probably a slip of the hand.
    pub fn named_nothing(&self) -> Vec<&str> {
        let left: std::collections::HashSet<String> =
            self.left().into_iter().filter(|l| l.reason == Reason::Asked).map(|l| l.path).collect();
        let there = |n: &str| left.contains(n) || left.contains(&format!("{n}/"));
        self.not.iter().map(|n| n.trim_end_matches('/')).filter(|n| !there(n)).collect()
    }
    /// Files that are left out because of their content just before or just after a step.
    pub fn out_at(&self, step: u32) -> std::collections::HashSet<String> {
        // How many of each file before the step, and after it. Nothing is copied: this is asked for thousands of steps.
        let mut there: HashMap<(&str, Reason), [i32; 2]> = HashMap::new();
        let mut base = 0;
        for (s, keep) in &self.pieces {
            for l in s.left.iter().filter(|l| by_content(l.reason)) {
                let n = there.entry((&l.path, l.reason)).or_default();
                for h in l.hits.iter().take_while(|h| (h.0 as usize) < *keep && h.0 + base <= step) {
                    n[0] += if h.0 + base < step { h.1 } else { 0 };
                    n[1] += h.1;
                }
            }
            base += *keep as u32;
        }
        there.into_iter().filter(|x| x.1.iter().any(|n| *n > 0)).map(|x| x.0 .0.to_string()).collect()
    }
    pub fn size(&self) -> u64 {
        self.pieces.iter().map(|p| p.0.size).sum()
    }
}

/// The files that are left out at the end of these pieces.
fn open_now(pieces: &[(Segment, usize)]) -> HashMap<String, Reason> {
    let mut now: HashMap<(String, Reason), i32> = HashMap::new();
    for (s, keep) in pieces {
        for l in s.left_until(*keep).filter(|l| by_content(l.reason)) {
            *now.entry((l.path.clone(), l.reason)).or_default() += l.now();
        }
    }
    now.into_iter().filter(|x| x.1 > 0).map(|x| x.0).collect()
}

fn never_falling(mut d: Vec<i64>) -> Vec<i64> {
    // For each length of a row the step with which it can end earliest, and for each step the one before it in its row.
    let mut ends: Vec<usize> = vec![];
    let mut before = vec![usize::MAX; d.len()];
    for k in 0..d.len() {
        let at = ends.partition_point(|&e| d[e] <= d[k]);
        if at > 0 {
            before[k] = ends[at - 1];
        }
        match ends.get_mut(at) {
            Some(e) => *e = k,
            None => ends.push(k),
        }
    }
    let mut good = vec![false; d.len()];
    let mut k = ends.last().copied().unwrap_or(usize::MAX);
    while k != usize::MAX {
        good[k] = true;
        k = before[k];
    }
    let mut last = good.iter().position(|g| *g).map_or(0, |k| d[k]);
    for k in 0..d.len() {
        if good[k] {
            last = d[k];
        }
        d[k] = last;
    }
    d
}

/// Where the list of a repository lies. `chosen`: the folder below which somebody wants it.
pub fn folder(from: &Path, chosen: Option<&Path>) -> Result<PathBuf, Error> {
    place(&Repo::discover(from)?, chosen)
}
/// Deletes the list, and nothing that it did not write itself.
pub fn delete(folder: &Path) -> Result<usize, Error> {
    let mut n = 0;
    for e in std::fs::read_dir(folder).into_iter().flatten().flatten().filter(|e| is_ours(&e.path())) {
        std::fs::remove_file(e.path()).map_err(|x| Error::Io(format!("{}: {x}", e.path().display())))?;
        n += 1;
    }
    let _ = std::fs::remove_dir(folder);
    Ok(n)
}
/// Did this program write this file as a part of a list? Its name and its first bytes must both say so.
fn is_ours(path: &Path) -> bool {
    let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let half = name.ends_with(".half");
    let made = name
        .strip_suffix(".words")
        .or(name.strip_suffix(".half"))
        .is_some_and(|n| n.len() == 32 && n.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    if name != "branches" && !made || !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
        return false;
    }
    let mut start = vec![];
    if std::fs::File::open(path).and_then(|f| f.take(16).read_to_end(&mut start)).is_err() {
        return false;
    }
    // A run that was stopped can leave an empty file.
    start == index::MAGIC || start.starts_with(VIEWS.as_bytes()) || half && start.is_empty()
}

fn place(repo: &Repo, chosen: Option<&Path>) -> Result<PathBuf, Error> {
    let own = |above: &Path| {
        let inside = above.join("grepback");
        can_write(&inside).then_some(inside)
    };
    let io = |p: &Path, e: std::io::Error| Error::Io(format!("{}: {e}", p.display()));
    if let Some(f) = chosen {
        std::fs::create_dir_all(f).map_err(|e| io(f, e))?;
        return own(f).ok_or_else(|| Error::Io(format!("{}: no list can be written here", f.display())));
    }
    if !lies_in_a_project(&repo.common) {
        if let Some(f) = own(&repo.common) {
            return Ok(f);
        }
    }
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let cache = var("XDG_CACHE_HOME").or(var("LOCALAPPDATA")).or(var("HOME").map(|h| h.join(".cache")));
    let Some(cache) = cache else { return Err(Error::Io("no place for the list: give one with --list-dir".into())) };
    let name = Oid::new(&sha1(repo.common.to_string_lossy().as_bytes())).hex(grepback_git::OidKind::Sha1);
    let folder = cache.join("grepback").join(name);
    let other =
        |why: &str| Error::Io(format!("{}: {why}. Name another place for the list: --list-dir DIR", folder.display()));
    std::fs::create_dir_all(&folder).map_err(|e| other(&e.to_string()))?;
    own(&folder).ok_or_else(|| other("no list can be written here"))
}
/// A repository without files of its own that lies as a plain folder in the files of another project. `git clone` brings
/// such a folder with everything in it, also with links and with a list that somebody has made up. It never brings a folder
/// named `.git`, so a whole project inside another one is safe.
fn lies_in_a_project(common: &Path) -> bool {
    if common.file_name().is_some_and(|n| n == ".git") {
        return false;
    }
    let above = |dir: &Path| {
        let git = dir.join(".git");
        std::fs::symlink_metadata(&git).is_ok() && !common.starts_with(&git)
    };
    common.ancestors().skip(1).any(above)
}
/// Is this a real folder, not a link to one, in which files can be made? It is made when it is not there.
fn can_write(dir: &Path) -> bool {
    match std::fs::symlink_metadata(dir) {
        Ok(m) if !m.is_dir() => return false,
        Ok(_) => {}
        Err(_) if std::fs::create_dir(dir).is_err() => return false,
        Err(_) => {}
    }
    let p = dir.join(format!("{}.half", new_name()));
    index::new_file(&p).is_ok() && std::fs::remove_file(&p).is_ok()
}
/// 32 digits that nobody can guess. The two numbers of a `RandomState` come from the system.
pub fn new_name() -> String {
    let part = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", part(), part())
}

/// Writes under a name of its own first. A list that is half written is never seen by anybody.
fn save(folder: &Path, write: impl FnOnce(&Path) -> Result<(), Error>) -> Result<PathBuf, Error> {
    let name = new_name();
    let half = folder.join(format!("{name}.half"));
    if let Err(e) = write(&half) {
        let _ = std::fs::remove_file(&half);
        return Err(e);
    }
    let path = folder.join(format!("{name}.words"));
    std::fs::rename(&half, &path).map_err(|e| Error::Io(format!("{}: {e}", folder.display())))?;
    Ok(path)
}

/// Do the pieces belong to this branch? The first step, the last one and twenty others are compared with the
/// repository. So a list of another project is noticed. Numbers that somebody has made up are not: a list is as
/// trustworthy as the one who made it.
fn fits(repo: &Repo, pieces: &[(Segment, usize)], tip: Oid) -> bool {
    let all: usize = pieces.iter().map(|p| p.1).sum();
    let step = |mut k: usize| {
        for (s, keep) in pieces {
            if k < *keep {
                return Some(s.step(k));
            }
            k -= keep;
        }
        None
    };
    let Ok(mut r) = repo.reader(1 << 20) else { return false };
    let dice = std::collections::hash_map::RandomState::new();
    let chosen = (0..20u8).map(|n| (dice.hash_one(n) % all.max(1) as u64) as usize);
    let mut right = |k: usize| {
        let before = if k == 0 { None } else { step(k - 1).map(|s| s.id) };
        let (Some(s), Ok(c)) = (step(k), step(k).map_or(Err(()), |s| repo.commit(&mut r, &s.id).map_err(|_| ())))
        else {
            return false;
        };
        c.committed == s.date && c.parents.first().copied() == before && c.title.starts_with(&s.title)
    };
    all > 0 && step(all - 1).is_some_and(|s| s.id == tip) && [0, all - 1].into_iter().chain(chosen).all(&mut right)
}

fn rules(a: &About, repo: &Repo) -> String {
    let name = |paths: &[String]| {
        let mut paths = paths.to_vec();
        paths.sort();
        Oid::new(&sha1(paths.join("\0").as_bytes())).short()
    };
    let paths = if a.only.is_empty() { "all".into() } else { name(&a.only) };
    let not = if a.not.is_empty() { String::new() } else { format!(",not={}", name(&a.not)) };
    // A copy that was cut off can be fetched deeper. Then it begins at other commits, and the old list is of no use.
    let mut border: Vec<String> = repo.shallow.iter().map(|id| id.hex(repo.kind)).collect();
    border.sort();
    let border = if border.is_empty() { "full".into() } else { Oid::new(&sha1(border.concat().as_bytes())).short() };
    format!("skip={:x},paths={paths}{not},{border}", a.skip.0)
}
fn read_views(folder: &Path) -> Vec<View> {
    let text = std::fs::read_to_string(folder.join("branches")).unwrap_or_default();
    let mut lines = text.lines();
    if lines.next() != Some(VIEWS) {
        return vec![];
    }
    let one = |l: &str| {
        // A changed digit would cut a list short without a word. So each line ends with its checksum.
        let (l, sum) = l.rsplit_once(' ')?;
        if u32::from_str_radix(sum, 16) != Ok(crc32(l.as_bytes())) {
            return None;
        }
        let mut w = l.split(' ');
        let (rules, tip) = (w.next()?.to_string(), w.next()?.to_string());
        let pieces = w
            .map(|p| {
                let (name, keep) = p.split_once(':')?;
                // Only names that this program gives. A list must not lead to files somewhere else.
                let ok =
                    name.ends_with(".words") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b));
                ok.then_some((name.to_string(), keep.parse().ok()?))
            })
            .collect::<Option<_>>()?;
        Some(View { rules, tip, pieces })
    };
    lines.filter_map(one).collect()
}
fn write_views(folder: &Path, views: &[View]) -> Result<(), Error> {
    let io = |e: std::io::Error| Error::Io(format!("{}: {e}", folder.display()));
    let mut text = format!("{VIEWS}\n");
    for v in views {
        let mut line = format!("{} {}", v.rules, v.tip);
        v.pieces.iter().for_each(|(name, keep)| line += &format!(" {name}:{keep}"));
        text += &format!("{line} {:x}\n", crc32(line.as_bytes()));
    }
    let half = folder.join(format!("{}.half", new_name()));
    index::new_file(&half)?.write_all(text.as_bytes()).map_err(io)?;
    std::fs::rename(&half, folder.join("branches")).map_err(io)?;
    // Pieces that no branch uses any more. Young ones may belong to a run that is not finished yet.
    for e in std::fs::read_dir(folder).map_err(io)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let used = name == "branches" || views.iter().any(|v| v.pieces.iter().any(|p| p.0 == name));
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if !used && old.is_some_and(|t| t > Duration::from_secs(600)) && is_ours(&e.path()) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    Ok(())
}
fn open_pieces(folder: &Path, v: &View) -> Option<Vec<(Segment, usize)>> {
    v.pieces
        .iter()
        .map(|(name, keep)| Segment::open(&folder.join(name)).ok().filter(|s| *keep <= s.steps()).map(|s| (s, *keep)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::never_falling;
    #[test]
    fn wrong_clocks() {
        assert_eq!(never_falling(vec![10, 11, 9999, 12, 13, 0, 14]), [10, 11, 11, 12, 13, 13, 14]);
        assert_eq!(never_falling(vec![0, 10, 10, 11]), [0, 10, 10, 11]);
        assert_eq!(never_falling(vec![5000, 10, 11]), [10, 10, 11]);
        assert_eq!(never_falling(vec![]), [0i64; 0]);
    }
}
