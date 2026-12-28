//! The questions, and their answers.

use crate::count::{count, Task};
use crate::day::{self, DAY};
use crate::list::List;
use crate::skip::{Left, Reason, HEAD};
use crate::stay::{by_content, count_stays};
use crate::story::Still;
use crate::version::Version;
use crate::walk::{all_commits, commits_from, walk, Line, Reached, Step};
use crate::words::{self, is_tight, is_word_char, Needle, LONGEST};
pub use crate::words::{parts, How};
use crate::{each, secret, Error, Progress};
use grepback_git::{Commit, Oid};
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};

/// The steps at which a number changed, and by how much.
pub type Hits = Vec<(u32, i64)>;

/// The answer to "how often, and when?".
#[derive(Clone, Debug)]
pub struct Found {
    pub asked: String,
    /// The words of the list that fit, the most frequent first. Empty for a piece of text with more than one word.
    pub words: Vec<(String, i64)>,
    pub hits: Hits,
}

/// The life of a word, told by its hits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Life {
    pub first: Option<u32>,
    pub now: i64,
    /// The step with the highest number, and the number.
    pub peak: (u32, i64),
    /// Each time it was gone: with which step it went, and with which one it came back.
    pub gone: Vec<(u32, Option<u32>)>,
}
impl Life {
    pub fn of(hits: &Hits) -> Life {
        let mut l = Life { first: hits.first().map(|h| h.0), ..Default::default() };
        for &(step, n) in hits {
            if l.now == 0 {
                if let Some(g) = l.gone.last_mut() {
                    g.1 = Some(step);
                }
            }
            l.now += n;
            if l.now > l.peak.1 {
                l.peak = (step, l.now);
            }
            if l.now == 0 {
                l.gone.push((step, None));
            }
        }
        l
    }
    /// The step with which it left for good.
    pub fn left(&self) -> Option<u32> {
        self.gone.last().filter(|g| g.1.is_none()).map(|g| g.0)
    }
}

/// The number after each of `n` equal parts of the time from `from` to `to`. Each one is exact for the end of its part.
pub fn curve(dates: &[i64], hits: &Hits, from: i64, to: i64, n: usize) -> Vec<i64> {
    let mut out = Vec::with_capacity(n);
    let (mut k, mut sum) = (0, 0);
    for i in 1..=n as i64 {
        let end = from + ((to - from) as i128 * i as i128 / n as i128) as i64;
        while k < hits.len() && dates[hits[k].0 as usize] <= end {
            sum += hits[k].1;
            k += 1;
        }
        out.push(sum);
    }
    out
}
/// The number after a step.
pub fn at(hits: &Hits, step: u32) -> i64 {
    hits.iter().take_while(|h| h.0 <= step).map(|h| h.1).sum()
}

/// A word that came for the first time.
#[derive(Clone, Debug)]
pub struct New {
    pub word: String,
    pub first: u32,
    pub now: i64,
    /// So many came with its first step.
    pub came: i64,
    /// In how many files written by hand it stands. Filled in by those who ask for it.
    pub files: u32,
}
/// A word that was there before and is gone now.
#[derive(Clone, Debug)]
pub struct Went {
    pub word: String,
    pub left: u32,
    /// The number before its last change.
    pub before: i64,
    pub files: u32,
}

/// One file in which the number of a word changed with one step.
#[derive(Clone, Debug)]
pub struct FileChange {
    pub path: String,
    pub before: i64,
    pub after: i64,
    /// The places with their neighbours: lines that went (of the file before) or came (of the file after).
    pub places: Vec<Vec<Shown>>,
    /// So many more places are not shown.
    pub more: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub number: usize,
    pub text: String,
    /// The word is in this line.
    pub hit: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Came,
    Left,
    /// The number of the whole project did not change with this step.
    Moved,
}
/// Why a word came or went.
#[derive(Clone, Debug)]
pub struct Why {
    pub step: u32,
    pub kind: Kind,
    pub message: String,
    /// For the person at this computer only.
    pub author: String,
    pub files: Vec<FileChange>,
    /// The change came with the merge of a branch: this is the commit on that branch.
    pub inside: Option<(Oid, i64, String)>,
}

/// When will the old name be gone?
#[derive(Clone, Debug, PartialEq)]
pub enum Pace {
    /// It is gone already.
    Gone,
    /// Too few steps to say anything, or it does not fall.
    No(&'static str),
    /// Between these two days, when it goes on like in the periods that were looked at.
    Between { from: i64, to: i64, periods: Vec<(i64, i64)> },
}

/// The answer for a build machine.
#[derive(Clone, Debug)]
pub struct Check {
    pub asked: String,
    /// The number that must not be passed, and where it comes from.
    pub allowed: i64,
    pub now: i64,
    /// Where new ones came.
    pub files: Vec<FileChange>,
    /// More of it, in files that are not counted.
    pub uncounted: Still,
    /// There is more than in the base, and the base has changes that are not here yet: the commit at which the two parted,
    /// and the number there. Then "more" can be the work of the others.
    pub parted: Option<(Oid, i64)>,
}
impl Check {
    pub fn ok(&self) -> bool {
        self.now <= self.allowed
    }
}

/// Commits, and how much each one changed a number.
pub(crate) type Commits = Vec<(Step, i64)>;
pub(crate) fn of_steps(line: &Line, hits: Vec<(u32, i64)>) -> Commits {
    hits.into_iter().map(|(k, n)| (line.steps[k as usize].clone(), n)).collect()
}

const CONTEXT: usize = 2;
const PLACES: usize = 3;

impl List {
    /// The hits of exactly this word. Quick: it reads two small blocks.
    pub fn word(&self, w: &str) -> Result<Hits, Error> {
        let mut out = vec![];
        let mut base = 0;
        for (s, keep) in &self.pieces {
            if let Some((_, hits)) = s.find(w.as_bytes())? {
                let inside = hits.into_iter().filter(|h| (h.0 as usize) < *keep);
                out.extend(inside.map(|(step, n)| (step + base, n)));
            }
            base += *keep as u32;
        }
        Ok(out)
    }

    /// Goes through all words of one piece in all threads.
    fn all<T: Send>(
        &self,
        piece: usize,
        p: &Progress,
        from: &[u8],
        look: impl Fn(&crate::index::Entry, &dyn Fn() -> Result<Hits, Error>) -> Result<Option<T>, Error> + Sync,
        stop: impl Fn(&[u8]) -> bool + Sync,
    ) -> Result<Vec<T>, Error> {
        const TOGETHER: usize = 64;
        let base: usize = self.pieces[..piece].iter().map(|x| x.1).sum();
        let (s, keep) = &self.pieces[piece];
        let first = s.block_of(from);
        let blocks = s.blocks() - first.min(s.blocks());
        let found = each(p, blocks.div_ceil(TOGETHER), |todo| {
            let mut out = vec![];
            while let Some(k) = todo.next() {
                for b in first + k * TOGETHER..first + ((k + 1) * TOGETHER).min(blocks) {
                    if stop(s.first_of(b)) {
                        break;
                    }
                    let hits = std::cell::OnceCell::new();
                    for e in s.names(b)? {
                        let get = || -> Result<Hits, Error> {
                            if hits.get().is_none() {
                                let _ = hits.set(s.hits(b)?);
                            }
                            let raw = hits.get().map_or(&[][..], |v: &Vec<u8>| v);
                            let list = s.hits_of(raw, &e)?.into_iter().filter(|h| (h.0 as usize) < *keep);
                            Ok(list.map(|(step, n)| (step + base as u32, n)).collect())
                        };
                        out.extend(look(&e, &get)?);
                    }
                }
            }
            Ok(out)
        })?;
        Ok(found.into_iter().flatten().collect())
    }

    /// All words with their numbers after a step. For the proof against git.
    pub fn counts(&self, step: u32, p: &Progress) -> Result<BTreeMap<String, i64>, Error> {
        let mut out = BTreeMap::new();
        for piece in 0..self.pieces.len() {
            let look = |e: &crate::index::Entry, hits: &dyn Fn() -> Result<Hits, Error>| {
                Ok(Some((String::from_utf8_lossy(&e.word).into_owned(), at(&hits()?, step))))
            };
            for (w, n) in self.all(piece, p, b"", look, |_| false)? {
                *out.entry(w).or_default() += n;
            }
        }
        out.retain(|_, n| *n != 0);
        Ok(out)
    }

    /// The answer to one question: a word, a part of names, or any piece of text.
    pub fn find(&self, asked: &str, how: How, p: &Progress) -> Result<Found, Error> {
        if asked.trim().is_empty() {
            return Err(Error::Question("an empty word cannot be looked up".into()));
        }
        let mut single = vec![];
        words::all(asked.as_bytes(), &mut |w| single.push(w.to_vec()));
        if single != [asked.as_bytes()] {
            if asked.chars().all(is_word_char) && asked.len() > LONGEST && !asked.chars().any(is_tight) {
                return Err(Error::Question(format!("words of more than {LONGEST} bytes are not in the list")));
            }
            if how != How::Exact && !asked.chars().any(is_tight) {
                return Err(Error::Question("text with more than one word can only be looked up as it stands".into()));
            }
            // More than one word, or signs between them: read the history again, only for this text.
            return Ok(Found { asked: asked.into(), words: vec![], hits: self.text(&Needle::new(asked), p)? });
        }
        if how == How::Exact {
            let hits = self.word(asked)?;
            let words = vec![(asked.to_string(), hits.iter().map(|h| h.1).sum())];
            return Ok(Found { asked: asked.into(), words, hits });
        }
        let needle = Needle::like(asked, how);
        let from = if how == How::Start { asked.as_bytes() } else { b"" };
        let behind =
            |first: &[u8]| how == How::Start && first > asked.as_bytes() && !first.starts_with(asked.as_bytes());
        let mut sums: BTreeMap<u32, i64> = BTreeMap::new();
        let mut names: HashMap<String, i64> = HashMap::new();
        for piece in 0..self.pieces.len() {
            let look = |e: &crate::index::Entry, hits: &dyn Fn() -> Result<Hits, Error>| {
                let w = String::from_utf8_lossy(&e.word);
                let n = needle.times(&w);
                Ok(if n > 0 { Some((w.into_owned(), n, hits()?)) } else { None })
            };
            for (w, n, hits) in self.all(piece, p, from, look, behind)? {
                let now = names.entry(w).or_default();
                for (step, k) in hits {
                    *sums.entry(step).or_default() += n * k;
                    *now += k;
                }
            }
        }
        let mut words: Vec<(String, i64)> = names.into_iter().collect();
        words.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Ok(Found { asked: asked.into(), words, hits: sums.into_iter().filter(|h| h.1 != 0).collect() })
    }

    /// The whole line of steps, for questions that go to the repository itself.
    pub(crate) fn line(&self) -> Result<Line, Error> {
        let (line, _) = crate::walk::main_line(&self.repo, self.tip, |_| false)?;
        Ok(line)
    }
    /// Any piece of text, counted through the stored differences like the words, but only this one.
    fn text(&self, needle: &Needle, p: &Progress) -> Result<Hits, Error> {
        let walked = walk(&self.repo, &self.line()?, self.skip, self.area(), p)?;
        let task = Task { needle: Some(needle), ..Task::new(self.skip) };
        let (c, _) = count_stays(self.repo.store()?, walked, &HashMap::new(), task, p)?;
        Ok(c.needle())
    }
    /// Every commit of every merged branch that changed the number of this text, oldest first.
    /// The list knows only the main line, so this reads the history again.
    pub fn commits(&self, needle: &Needle, p: &Progress) -> Result<Commits, Error> {
        let line = all_commits(&self.repo, self.tip, false, usize::MAX)?;
        line.map_or(Ok(vec![]), |line| Ok(self.commits_of(&line, needle, p)?.0))
    }
    /// Also the files that were not counted there.
    pub(crate) fn commits_of(&self, line: &Line, needle: &Needle, p: &Progress) -> Result<(Commits, Vec<Left>), Error> {
        let mut walked = walk(&self.repo, line, self.skip, self.area(), p)?;
        // Files that the main line leaves out are left out here, too.
        let out: HashSet<String> = self.left().into_iter().filter(|l| by_content(l.reason)).map(|l| l.path).collect();
        walked.without(&out);
        let task = Task { needle: Some(needle), ..Task::new(self.skip) };
        let c = count(self.repo.store()?, walked, task, p)?;
        let hits = of_steps(line, c.needle());
        let mut left = c.left;
        left.extend(out.into_iter().map(|path| Left { path, reason: Reason::Minified, hits: vec![] }));
        Ok((hits, left))
    }

    /// Words that came for the first time with step `since` or later, and are still there.
    pub fn new_words(&self, since: u32, p: &Progress) -> Result<Vec<New>, Error> {
        let mut out: HashMap<Vec<u8>, New> = HashMap::new();
        let mut base = 0;
        for piece in 0..self.pieces.len() {
            let keep = self.pieces[piece].1 as u32;
            if base + keep > since {
                let whole = self.pieces[piece].0.steps() == keep as usize;
                let look = |e: &crate::index::Entry, hits: &dyn Fn() -> Result<Hits, Error>| {
                    if whole && e.first + base < since {
                        return Ok(None);
                    }
                    let h = hits()?;
                    let l = Life::of(&h);
                    let came = h.first().map_or(0, |h| h.1);
                    Ok(l.first.filter(|f| *f >= since).map(|f| (e.word.clone(), f, l.now, came)))
                };
                for (word, first, now, came) in self.all(piece, p, b"", look, |_| false)? {
                    match out.get_mut(&word) {
                        Some(n) => n.now += now,
                        None => {
                            // Was it there before, in an older piece?
                            let name = String::from_utf8_lossy(&word).into_owned();
                            let mut start = 0;
                            let mut old = false;
                            for (s, k) in &self.pieces[..piece] {
                                if let Some((_, hits)) = s.find(&word)? {
                                    old |= hits.iter().any(|h| (h.0 as usize) < *k && h.0 + start < since);
                                }
                                start += *k as u32;
                            }
                            if !old {
                                out.insert(word, New { word: name, first, now, came, files: 0 });
                            }
                        }
                    }
                }
            }
            base += keep;
        }
        let mut out: Vec<New> = out.into_values().filter(|n| n.now > 0).collect();
        out.sort_unstable_by(|a, b| b.now.cmp(&a.now).then_with(|| a.word.cmp(&b.word)));
        Ok(out)
    }

    /// Words that came for the first time with this step, and how often. Also those that have gone since.
    pub(crate) fn born(&self, step: u32, p: &Progress) -> Result<Vec<(String, i64)>, Error> {
        let mut base = 0;
        for piece in 0..self.pieces.len() {
            let keep = self.pieces[piece].1 as u32;
            if step >= base + keep {
                base += keep;
                continue;
            }
            let look = |e: &crate::index::Entry, hits: &dyn Fn() -> Result<Hits, Error>| {
                if e.first + base != step {
                    return Ok(None);
                }
                for (s, k) in &self.pieces[..piece] {
                    if s.find(&e.word)?.is_some_and(|(_, hits)| hits.iter().any(|h| (h.0 as usize) < *k)) {
                        return Ok(None);
                    }
                }
                let n = hits()?.first().map_or(0, |h| h.1);
                Ok(Some((String::from_utf8_lossy(&e.word).into_owned(), n)))
            };
            return self.all(piece, p, b"", look, |_| false);
        }
        Ok(vec![])
    }

    /// Words that were there before step `since` and are gone now.
    pub fn gone_words(&self, since: u32, p: &Progress) -> Result<Vec<Went>, Error> {
        let mut names: HashSet<Vec<u8>> = HashSet::new();
        let mut base = 0;
        for piece in 0..self.pieces.len() {
            let keep = self.pieces[piece].1 as u32;
            if base + keep > since {
                // Only words that lost something in this piece can be gone.
                let look = |e: &crate::index::Entry, hits: &dyn Fn() -> Result<Hits, Error>| {
                    Ok(hits()?.last().is_some_and(|h| h.0 >= since && h.1 < 0).then(|| e.word.clone()))
                };
                names.extend(self.all(piece, p, b"", look, |_| false)?);
            }
            base += keep;
        }
        let mut out = vec![];
        for w in names {
            let word = String::from_utf8_lossy(&w).into_owned();
            let hits = self.word(&word)?;
            let l = Life::of(&hits);
            if let Some(left) = l.left().filter(|s| *s >= since && l.first < Some(since)) {
                out.push(Went { word, left, before: -hits.last().map_or(0, |h| h.1), files: 0 });
            }
        }
        out.sort_unstable_by(|a, b| b.before.cmp(&a.before).then_with(|| a.word.cmp(&b.word)));
        Ok(out)
    }

    /// Other words that begin like this one: the most used of those that share most letters with it.
    pub fn near(&self, asked: &str, most: usize, p: &Progress) -> Result<Vec<String>, Error> {
        let small: Vec<char> = asked.to_lowercase().chars().collect();
        let signs = (!asked.is_ascii()).then(|| words::apart(asked));
        let typed = words::loose(asked);
        let mut best: HashMap<String, (usize, i64)> = HashMap::new();
        for piece in 0..self.pieces.len() {
            let look = |e: &crate::index::Entry, _: &dyn Fn() -> Result<Hits, Error>| {
                let w = String::from_utf8_lossy(&e.word);
                let same = w.chars().flat_map(char::to_lowercase).zip(&small).take_while(|(a, b)| a == *b).count();
                // The same signs on the screen, written in another way: the best answer of all.
                let twin = signs.as_ref().is_some_and(|l| !w.is_ascii() && words::apart(&w) == *l);
                // As people type it: without marks, and with one form of the letter for all.
                let sister = signs.is_some() && !w.is_ascii() && words::loose(&w) == typed;
                let same = if twin {
                    usize::MAX
                } else if sister {
                    usize::MAX - 1
                } else {
                    same
                };
                let good = twin
                    || sister
                    || same >= small.len().min(3) && same * 3 >= small.len() * 2 && !secret::is_secret(&w);
                Ok(good.then(|| (w.into_owned(), same, e.now)))
            };
            for (w, same, now) in self.all(piece, p, b"", look, |_| false)? {
                let x = best.entry(w).or_insert((same, 0));
                x.1 += now;
            }
        }
        best.remove(asked);
        let mut list: Vec<_> = best.into_iter().collect();
        let longest = list.iter().map(|x| x.1 .0).max().unwrap_or(0);
        list.retain(|x| x.1 .0 == longest);
        list.sort_unstable_by(|a, b| b.1 .1.cmp(&a.1 .1).then_with(|| a.0.cmp(&b.0)));
        Ok(list.into_iter().take(most).map(|x| x.0).collect())
    }

    /// All tags, with the step of the main line at which each one stands or from which its branch went off.
    pub fn tags(&self) -> Result<Vec<Version>, Error> {
        let ours: HashMap<Oid, u32> = (0..self.steps()).map(|k| (self.id(k), k as u32)).collect();
        let mut r = self.repo.reader(1 << 22)?;
        // Where the branch of a commit beside the main line went off (`None`: nowhere). Many tags stand on one branch, and so
        // no commit is read twice.
        let mut passed: HashMap<Oid, Option<u32>> = HashMap::new();
        let mut out = vec![];
        for (name, _) in self.repo.refs() {
            let Some(short) = name.strip_prefix("refs/tags/") else { continue };
            // A tag can name a file or a folder, too. That is no version.
            let Ok(mut id) = self.repo.resolve(&name) else { continue };
            let mut way = vec![];
            let found = loop {
                if let Some(&step) = ours.get(&id) {
                    break Some(step);
                }
                if let Some(&known) = passed.get(&id) {
                    break known;
                }
                way.push(id);
                match self.repo.commit(&mut r, &id)?.parents.first() {
                    Some(q) => id = *q,
                    None => break None,
                }
            };
            if let Some(step) = found {
                // The tag itself stands on the main line when the way to it is empty.
                let beside = !way.is_empty() || passed.contains_key(&id);
                out.push(Version { step, beside, name: secret::line(short) });
            }
            passed.extend(way.into_iter().map(|c| (c, found)));
        }
        out.sort_unstable();
        Ok(out)
    }

    /// Notes that people leave for later: how many more (or fewer) there are since a step, and how many there are now.
    pub fn notes(&self, since: u32) -> Result<Vec<(&'static str, i64, i64)>, Error> {
        let one = |w: &'static str| {
            let hits = self.word(w)?;
            let sum = |from: u32| hits.iter().filter(|h| h.0 >= from).map(|h| h.1).sum::<i64>();
            Ok((w, sum(since), sum(0)))
        };
        let all: Result<Vec<_>, Error> = ["TODO", "FIXME", "HACK", "XXX"].into_iter().map(one).collect();
        Ok(all?.into_iter().filter(|n| n.1 != 0 || n.2 != 0).collect())
    }

    /// The first step that is newer than a day (`2026-12-01`), a time (`7d`, `2w`, `3m`, `1y`), or a branch, tag or commit.
    pub fn since(&self, what: &str, dates: &[i64]) -> Result<u32, Error> {
        if let Some((day, _)) = since_day(what, dates) {
            return Ok(dates.partition_point(|d| *d < day) as u32);
        }
        // The newest step that the other branch also has.
        let ours: HashMap<Oid, u32> = (0..self.steps()).map(|k| (self.id(k), k as u32)).collect();
        let mut r = self.repo.reader(1 << 24)?;
        let mut todo = vec![self.repo.resolve(what)?];
        let mut seen = HashSet::new();
        let mut best = None;
        while let Some(id) = todo.pop() {
            if let Some(&k) = ours.get(&id) {
                best = best.max(Some(k));
            } else if seen.insert(id) {
                todo.extend(self.repo.commit(&mut r, &id)?.parents);
            }
        }
        best.map(|k| k + 1).ok_or_else(|| Error::Question(format!("'{what}' and this branch have no common step")))
    }

    fn tree(&self, step: u32) -> Result<Oid, Error> {
        let mut r = self.repo.reader(1 << 20)?;
        Ok(r.commit(&self.id(step as usize))?.tree)
    }

    /// In which files did the number of these texts change between two states of the project?
    fn between(
        &self,
        old: Option<Oid>,
        new: Oid,
        needle: &Needle,
        out: &HashSet<String>,
    ) -> Result<Vec<FileChange>, Error> {
        #[derive(Default)]
        struct Side {
            count: i64,
            lines: Vec<String>,
            /// Numbers of the lines with a hit.
            hits: Vec<usize>,
        }
        let line = Line { steps: vec![], trees: vec![(old, new)], cut: false };
        let mut w = walk(&self.repo, &line, self.skip, self.area(), &Progress::new(1))?;
        w.without(out);
        let mut r = self.repo.reader(1 << 24)?;
        let mut files: BTreeMap<&str, [Side; 2]> = BTreeMap::new();
        for e in &w.events {
            let (_, text) = r.object(e.blob)?;
            if self.skip.content(&text[..text.len().min(HEAD)], text.len()).is_some() {
                continue;
            }
            let mut places = vec![];
            needle.places(&text, 0, text.len(), &mut |at| places.push(at));
            if places.is_empty() {
                continue;
            }
            places.sort_unstable();
            let side = &mut files.entry(&w.paths[e.path as usize]).or_default()[(e.n > 0) as usize];
            side.count += places.len() as i64;
            let mut at = 0;
            for l in text.split_inclusive(|&b| b == b'\n') {
                let end = at + l.len();
                if places.iter().any(|p| (at..end).contains(p)) {
                    side.hits.push(side.lines.len());
                }
                side.lines.push(String::from_utf8_lossy(l).trim_end().to_string());
                at = end;
            }
        }
        // A line that only moved, also into another file, is no news.
        let mut moved: HashMap<String, i64> = HashMap::new();
        for f in files.values() {
            for (k, side) in f.iter().enumerate() {
                for &h in &side.hits {
                    *moved.entry(side.lines[h].trim().to_string()).or_default() += 2 * k as i64 - 1;
                }
            }
        }
        let mut out = vec![];
        for (path, [a, b]) in files {
            let went = a.count > b.count || a.count == b.count && b.lines.is_empty();
            let (side, sign) = if went { (&a, -1) } else { (&b, 1) };
            let mut news = vec![];
            for &h in &side.hits {
                let n = moved.entry(side.lines[h].trim().to_string()).or_default();
                if *n * sign > 0 {
                    *n -= sign;
                    news.push(h);
                }
            }
            if news.is_empty() && a.count == b.count {
                continue;
            }
            let mut places: Vec<Vec<Shown>> = vec![];
            let mut end = 0;
            let mut more = 0;
            for &h in &news {
                let (from, to) = (h.saturating_sub(CONTEXT), (h + CONTEXT + 1).min(side.lines.len()));
                let show =
                    |k: usize| Shown { number: k + 1, text: secret::line(&side.lines[k]), hit: side.hits.contains(&k) };
                let full = places.len() == PLACES;
                match places.last_mut() {
                    Some(l) if from <= end => l.extend((end..to).map(show)),
                    _ if full => {
                        more += 1;
                        continue;
                    }
                    _ => places.push((from..to).map(show).collect()),
                }
                end = to;
            }
            out.push(FileChange { path: path.to_string(), before: a.count, after: b.count, places, more });
        }
        out.sort_by_key(|f| -(f.after - f.before).abs());
        Ok(out)
    }

    /// The change with which these words came or went, the lines, the message. `Moved`: the number of the whole project
    /// stayed the same with this change, so both sides are shown.
    pub fn why(&self, step: u32, needle: &Needle, kind: Kind) -> Result<Why, Error> {
        let old = step.checked_sub(1).map(|s| self.tree(s)).transpose()?;
        let out = self.out_at(step);
        let mut files = self.between(old, self.tree(step)?, needle, &out)?;
        files.retain(|f| match kind {
            Kind::Came => f.after > f.before,
            Kind::Left => f.after < f.before,
            Kind::Moved => f.after != f.before,
        });
        let mut r = self.repo.reader(1 << 24)?;
        let id = self.id(step as usize);
        let c = self.repo.commit(&mut r, &id)?;
        let inside = match kind {
            Kind::Moved => None,
            _ if c.parents.len() < 2 => None,
            _ => self.on_branch(&c, needle, kind == Kind::Came, &out)?,
        };
        let message = secret::message(&c.message);
        Ok(Why { step, kind, message, author: secret::line(c.author_for_local_eyes()), files, inside })
    }

    /// The message of a change, as it is shown.
    pub fn message(&self, step: u32) -> Result<String, Error> {
        let mut r = self.repo.reader(1 << 20)?;
        Ok(secret::message(&self.repo.commit(&mut r, &self.id(step as usize))?.message))
    }

    /// A branch was merged with this commit. Which of its commits brought the word (the oldest), or took it out (the newest)?
    fn on_branch(
        &self,
        merge: &Commit,
        needle: &Needle,
        came: bool,
        out: &HashSet<String>,
    ) -> Result<Option<(Oid, i64, String)>, Error> {
        const MOST: usize = 5000;
        let mut r = self.repo.reader(1 << 24)?;
        // Newest first, from both sides. What the main line can reach, too, does not belong to the branch.
        let mut heap = BinaryHeap::new();
        let mut main: HashSet<Oid> = HashSet::new();
        let mut seen: HashMap<Oid, Commit> = HashMap::new();
        for (k, &id) in merge.parents.iter().enumerate() {
            let c = self.repo.commit(&mut r, &id)?;
            if k == 0 {
                main.insert(id);
            }
            heap.push((c.committed, id));
            seen.insert(id, c);
        }
        let mut branch = vec![];
        while let Some((_, id)) = heap.pop() {
            if heap.iter().all(|x| main.contains(&x.1)) && main.contains(&id) || seen.len() > MOST {
                break;
            }
            let c = seen[&id].clone();
            let of_main = main.contains(&id);
            if !of_main {
                branch.push(id);
            }
            for q in &c.parents {
                if of_main {
                    main.insert(*q);
                }
                if !seen.contains_key(q) {
                    let d = self.repo.commit(&mut r, q)?;
                    heap.push((d.committed, *q));
                    seen.insert(*q, d);
                }
            }
        }
        branch.retain(|id| !main.contains(id));
        if came {
            branch.reverse();
        }
        for id in branch {
            let c = &seen[&id];
            // Merges inside the branch only bring what somebody else wrote.
            if c.parents.len() > 1 {
                continue;
            }
            let old = match c.parents.first() {
                Some(q) => Some(self.repo.commit(&mut r, q)?.tree),
                None => None,
            };
            let n: i64 = self.between(old, c.tree, needle, out)?.iter().map(|f| f.after - f.before).sum();
            if if came { n > 0 } else { n < 0 } {
                return Ok(Some((id, c.committed, secret::line(&c.title))));
            }
        }
        Ok(None)
    }

    /// How often a text stands in one state of the project.
    pub fn count_in(&self, tree: Oid, needle: &Needle, p: &Progress) -> Result<i64, Error> {
        let line = Line { steps: vec![], trees: vec![(None, tree)], cut: false };
        let walked = walk(&self.repo, &line, self.skip, self.area(), p)?;
        let task = Task { needle: Some(needle), ..Task::new(self.skip) };
        Ok(count(self.repo.store()?, walked, task, p)?.needle().iter().map(|h| h.1).sum())
    }

    /// For a build machine: is there more of it than on another branch, or more than a fixed number?
    /// Each of the two states is judged by itself: a file counts when it is text of a fitting kind *in this state*. The
    /// rule of the whole stay is for the story of a word. Here it would let one long line, gone since long, switch off a
    /// file for the check.
    pub fn check(
        &self,
        asked: &str,
        how: How,
        base: Option<&str>,
        at_most: Option<i64>,
        p: &Progress,
    ) -> Result<Check, Error> {
        let needle = Needle::like(asked, how);
        let mut r = self.repo.reader(1 << 24)?;
        let head = r.commit(&self.tip)?.tree;
        let out = HashSet::new();
        let now = self.count_in(head, &needle, p)?;
        let uncounted = self.outside_at(&needle, self.steps() as u32 - 1, true)?;
        let mut files = vec![];
        let mut allowed = at_most.unwrap_or(i64::MAX);
        let mut parted = None;
        if let Some(base) = base {
            let base = self.repo.resolve(base)?;
            let tree = r.commit(&base)?.tree;
            files = self.between(Some(tree), head, &needle, &out)?;
            let grew: i64 = files.iter().map(|f| f.after - f.before).sum();
            files.retain(|f| f.after > f.before);
            allowed = allowed.min(now - grew);
            if grew > 0 {
                if let Some(id) = self.parted(base)? {
                    parted = Some((id, self.count_in(r.commit(&id)?.tree, &needle, p)?));
                }
            }
        }
        Ok(Check { asked: asked.into(), allowed, now, files, uncounted, parted })
    }
    /// The newest commit that this history and another one share. `None`: everything of the other one is here already, or
    /// they share nothing.
    fn parted(&self, base: Oid) -> Result<Option<Oid>, Error> {
        let ids = |tip: Oid, known: &HashSet<Oid>| commits_from(&self.repo, &[tip], known, true, usize::MAX);
        let all = |x: Option<Reached>| x.map(|x| x.1.into_keys().collect::<HashSet<_>>());
        let theirs = all(ids(base, &HashSet::new())?).unwrap_or_default();
        let ours = all(ids(self.tip, &theirs)?).unwrap_or_default();
        let mut r = self.repo.reader(1 << 22)?;
        let mut best: Option<(i64, Oid)> = theirs.contains(&self.tip).then_some((0, self.tip));
        for id in ours {
            for q in self.repo.commit(&mut r, &id)?.parents {
                if q == base {
                    return Ok(None);
                }
                if theirs.contains(&q) {
                    best = best.max(Some((self.repo.commit(&mut r, &q)?.committed, q)));
                }
            }
        }
        Ok(best.map(|b| b.1).filter(|id| *id != base))
    }
}

/// A quarter of a year in seconds: 91.25 days.
pub const QUARTER: i64 = 7_884_000;

/// The day that somebody means with `2026-12-01` or `7d`. `true`: it was counted back from the newest change.
pub fn since_day(what: &str, dates: &[i64]) -> Option<(i64, bool)> {
    let last = dates.last().copied().unwrap_or(0);
    let ago = what.strip_suffix(['d', 'w', 'm', 'y']).and_then(|n| n.parse::<i64>().ok()).filter(|n| *n < 10_000);
    match ago {
        Some(n) => {
            let k = ['d', 'w', 'm', 'y'].iter().position(|c| what.ends_with(*c)).unwrap_or(0);
            Some((last - n * DAY * [1, 7, 30, 365][k], true))
        }
        None => day::parse(what).map(|d| (d, false)),
    }
}

/// When will it be gone, if it goes on as in the last twelve months? A careful answer: the slowest and the fastest of the
/// last four quarters give the two days. If the number did not get less in one of them, there is no date.
/// The quarters end **today**, not at the newest change: a project that sleeps goes nowhere, and a date must not lie in
/// the past. The page in the browser counts with the same rule (`pace` in `web/app.js`).
pub fn pace(dates: &[i64], hits: &Hits, today: i64) -> Pace {
    let last = dates.last().copied().unwrap_or(0);
    let now: i64 = hits.iter().map(|h| h.1).sum();
    if now > 0 && today - last > QUARTER {
        return Pace::No("nothing has changed here for more than a quarter of a year");
    }
    pace_on(dates, hits, today.max(last))
}
/// How often it was there on an earlier day.
pub fn number_on(dates: &[i64], hits: &Hits, day: i64) -> i64 {
    hits.iter().take_while(|h| dates[h.0 as usize] <= day).map(|h| h.1).sum()
}
/// The same as somebody would have seen it on an earlier day. Shows how good the rule was.
pub fn pace_on(dates: &[i64], hits: &Hits, today: i64) -> Pace {
    let at = |t: i64| hits.iter().take_while(|h| dates[h.0 as usize] <= t).map(|h| h.1).sum::<i64>();
    if hits.first().is_none_or(|h| dates[h.0 as usize] > today) {
        return Pace::No("it was never there");
    }
    let now = at(today);
    if now == 0 {
        return Pace::Gone;
    }
    if dates[0] > today - 4 * QUARTER {
        return Pace::No("the history is younger than a year");
    }
    let lost: Vec<i64> = (0..4).map(|k| at(today - (k + 1) * QUARTER) - at(today - k * QUARTER)).collect();
    let (least, most) = (lost.iter().copied().min().unwrap_or(0), lost.iter().copied().max().unwrap_or(0));
    if least <= 0 {
        return Pace::No("it did not become less in each of the last four quarters");
    }
    if now / least > 80 {
        return Pace::No("at the slowest pace it takes more than twenty years");
    }
    let periods = lost.into_iter().map(|n| (91, n)).collect();
    Pace::Between { from: today + now * QUARTER / most, to: today + now * QUARTER / least, periods }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lives() {
        let l = Life::of(&vec![(2, 3), (5, -3), (7, 1), (9, 4), (12, -5)]);
        assert_eq!((l.first, l.now, l.peak, l.left()), (Some(2), 0, (9, 5), Some(12)));
        assert_eq!(l.gone, [(5, Some(7)), (12, None)]);
        assert_eq!(Life::of(&vec![]), Life::default());
    }
    #[test]
    fn dates_are_careful() {
        let dates: Vec<i64> = (0..100).map(|w| w * 7 * DAY).collect();
        let falling: Hits = std::iter::once((0, 200)).chain((1..100).map(|k| (k, -1))).collect();
        let Pace::Between { from, to, .. } = pace(&dates, &falling, dates[99]) else { panic!() };
        // 101 are left, one a week.
        let weeks = |t: i64| (t - dates[99]) / (7 * DAY);
        assert!((93..=108).contains(&weeks(from)) && (93..=108).contains(&weeks(to)), "{} {}", weeks(from), weeks(to));
        // Asked later, the date moves on; after a quarter without any change there is none, and never one in the past.
        for days in [0, 20, 80, 92, 400, 4000] {
            let today = dates[99] + days * DAY;
            match pace(&dates, &falling, today) {
                Pace::Between { from, to, .. } => assert!(days < 92 && today < from && from <= to, "{days}"),
                p => assert!(days > 80 && matches!(p, Pace::No(_)), "{days} {p:?}"),
            }
        }
        let stands: Hits = falling.iter().copied().filter(|h| h.0 < 80).collect();
        assert!(matches!(pace(&dates, &stands, dates[99]), Pace::No(_)));
        // A longer history: one year before, the same rule gave nearly the same day.
        let long: Vec<i64> = (0..200).map(|w| w * 7 * DAY).collect();
        let hits: Hits = std::iter::once((0, 300)).chain((1..200).map(|k| (k, -1))).collect();
        let Pace::Between { from, to, .. } = pace_on(&long, &hits, long[199] - 4 * QUARTER) else { panic!() };
        // 101 are left now, so the last one goes in week 300.
        assert!(from / (7 * DAY) <= 302 && 299 <= to / (7 * DAY), "{} {}", from / (7 * DAY), to / (7 * DAY));
        assert!(matches!(pace_on(&dates, &falling, dates[40]), Pace::No(_)));
        assert_eq!(pace(&dates, &vec![(0, 1), (3, -1)], dates[99]), Pace::Gone);
        assert!(matches!(pace(&[], &vec![], 5), Pace::No(_)));
    }
}
