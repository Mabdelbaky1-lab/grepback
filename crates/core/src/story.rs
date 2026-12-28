//! What the page tells beside the numbers: which words are worth a look, the last lines of a word, and what came in the
//! same change in which it went.

use crate::ask::{of_steps, parts, Hits, Life};
use crate::count::{count, Task, Words};
use crate::index::{Entry, Segment};
use crate::list::List;
use crate::people::People;
use crate::skip::{Left, Reason, Skip, HEAD};
use crate::walk::{all_commits, branches, commits_from, short_name, walk, Area, Line, Step};
use crate::words::{self, Needle};
use crate::{each, secret, Error, Progress};
use grepback_git::{Oid, Place};
use std::collections::{HashMap, HashSet};

/// Folders and endings in which data, tests and translations lie. Words that stand only there are answered when somebody
/// asks for them, but the program does not bring them up by itself.
fn by_hand(path: &str) -> bool {
    const FOLDERS: [&str; 16] = [
        "test",
        "tests",
        "testing",
        "__tests__",
        "spec",
        "specs",
        "fixtures",
        "testdata",
        "data",
        "locale",
        "locales",
        "i18n",
        "translations",
        "snapshots",
        "__snapshots__",
        "vendor",
    ];
    const ENDS: [&str; 13] = [
        ".dat", ".csv", ".tsv", ".json", ".svg", ".po", ".pot", ".xml", ".doctest", ".snap", ".golden", ".ipynb",
        ".ics",
    ];
    let mut folders = path.split('/').rev();
    let name = folders.next().unwrap_or("").to_ascii_lowercase();
    const PEOPLE: [&str; 9] =
        ["authors", "contributors", "credits", "maintainers", "thanks", "changelog", "changes", "news", "history"];
    !ENDS.iter().any(|e| name.ends_with(e))
        && !PEOPLE.contains(&name.split('.').next().unwrap_or(""))
        && !name.starts_with("test_")
        && !name.contains(".test.")
        && !folders.any(|f| FOLDERS.contains(&f.to_ascii_lowercase().as_str()))
}
/// Words that a person would call a name. Numbers, checksums and single letters are none.
pub fn is_name(w: &str) -> bool {
    let mark = w.chars().next().is_some_and(|c| c.is_numeric());
    let sum = w.len() >= 6 && w.bytes().all(|b| b.is_ascii_hexdigit()) && w.bytes().any(|b| b.is_ascii_digit());
    let letters = w.chars().filter(|c| c.is_alphabetic()).count();
    let digits = w.bytes().filter(u8::is_ascii_digit).count();
    // `QZK12RNSP6P6` is a piece of data, `SHA3_256` a name.
    let sum = sum || digits > 2 && !w.contains('_') && !w.chars().any(char::is_lowercase);
    !mark && !sum && letters > 2 && w.chars().count() < 40 && !secret::is_secret(w)
}

/// In how many files written by hand each word stands, the highest number of all states that were looked at.
/// `None`: the project is too large for this question. `people`: gets the names that stand behind "Copyright" there, and
/// the words that stand there as a password.
pub fn files_of(l: &List, steps: &[u32], people: &mut People) -> Result<Option<Files>, Error> {
    let newest = &steps[steps.len().saturating_sub(1)..];
    Ok(files_at(l, newest, steps, people, &Progress::new(1))?.map(|x| x.0))
}
pub type Files = HashMap<Vec<u8>, u32>;
/// What one thread read.
#[derive(Default)]
struct Read {
    words: Words,
    /// The different words of each text.
    texts: Vec<(Place, Vec<u32>)>,
    names: Vec<String>,
    hidden: HashSet<Vec<u8>>,
    /// Of each word: how often it stands there, how often of that where only a person or a site can stand, and how often
    /// behind an `@`.
    seen: Vec<[u32; 3]>,
    size: usize,
}
/// The same with all threads. First the states of `wanted`, the newest one first: a list of what went since a version is only
/// right when somebody has read that version. Then those of `steps`, spread over the time, until another gigabyte is read. The
/// second answer: so many of `wanted` were read. Only a very large project has more than there is time for.
pub fn files_at(
    l: &List,
    wanted: &[u32],
    steps: &[u32],
    people: &mut People,
    p: &Progress,
) -> Result<Option<(Files, usize)>, Error> {
    const ENOUGH: usize = 1 << 30;
    const MOST: usize = 12 << 30;
    const TOGETHER: usize = 32;
    let mut order: Vec<u32> = wanted.iter().rev().copied().collect();
    for gap in [8, 4, 2, 1] {
        let more: Vec<u32> = steps.iter().step_by(gap).filter(|s| !order.contains(s)).copied().collect();
        order.extend(more);
    }
    // Bytes of all texts that may be read.
    let mut enough = if wanted.len() > 1 { MOST } else { ENOUGH };
    let mut read = 0;
    let mut numbers = Words::default();
    let mut texts: HashMap<Place, Vec<u32>> = HashMap::new();
    let mut best: Vec<u32> = vec![];
    let mut seen: Vec<[u32; 3]> = vec![];
    let mut size = 0;
    for (n, step) in order.into_iter().enumerate() {
        let mut w = walk(&l.repo, &l.state(step)?, l.skip, l.area(), &Progress::new(1))?;
        w.without(&l.out_at(step));
        let here: Vec<Place> = w.events.iter().filter(|e| by_hand(&w.paths[e.path as usize])).map(|e| e.blob).collect();
        let mut fresh: Vec<Place> = here.iter().filter(|b| !texts.contains_key(b)).copied().collect();
        fresh.sort_unstable();
        fresh.dedup();
        // In the order of the pack, where versions that need each other lie side by side.
        let store = l.repo.store()?;
        fresh.sort_by_cached_key(|b| store.order(*b));
        p.start("reading the files", fresh.len().div_ceil(TOGETHER));
        let found = each(p, fresh.len().div_ceil(TOGETHER), |todo| {
            let mut r = l.repo.reader(1 << 24)?;
            let mut mine = Read::default();
            while let Some(k) = todo.next() {
                for &blob in fresh.iter().skip(k * TOGETHER).take(TOGETHER) {
                    let (_, text) = r.object(blob)?;
                    mine.size += text.len();
                    let words = mine.read(l, &text);
                    mine.texts.push((blob, words));
                }
            }
            Ok(mine)
        })?;
        for mine in found {
            let ours: Vec<u32> = (0..mine.words.len() as u32).map(|k| numbers.number(mine.words.get(k))).collect();
            seen.resize(numbers.len(), [0; 3]);
            for (n, k) in mine.seen.iter().zip(&ours) {
                (0..3).for_each(|i| seen[*k as usize][i] += n[i]);
            }
            texts.extend(
                mine.texts.into_iter().map(|(b, list)| (b, list.into_iter().map(|k| ours[k as usize]).collect())),
            );
            people.add(mine.names);
            people.hidden.extend(mine.hidden.iter().map(|w| String::from_utf8_lossy(w).into_owned()));
            size += mine.size;
        }
        if n == 0 && size > 2 * ENOUGH {
            return Ok(None);
        }
        let mut now = vec![0u32; numbers.len()];
        here.iter().flat_map(|b| &texts[b]).for_each(|&id| now[id as usize] += 1);
        best.resize(now.len(), 0);
        best.iter_mut().zip(now).for_each(|(a, b)| *a = b.max(*a));
        read += 1;
        if read == wanted.len() && read > 1 {
            enough = MOST.min(size + ENOUGH);
        }
        if size > enough {
            break;
        }
    }
    // `sexample` of `sexample@site.example` is a person, too, although no author writes the own name like that. Such a word
    // is answered when somebody types it, and nothing brings it up.
    let some = seen.iter().enumerate().filter(|(_, n)| n[1] + n[2] > 0);
    let some = some.map(|(k, n)| (String::from_utf8_lossy(numbers.get(k as u32)).into_owned(), n));
    let accounts: Vec<String> = some.filter(|(w, n)| people.is_account(w, n[0], n[1], n[2])).map(|x| x.0).collect();
    people.parts.extend(accounts);
    let rare = best.iter().enumerate().filter(|x| (1..4).contains(x.1));
    let rare = rare.map(|(k, n)| (String::from_utf8_lossy(numbers.get(k as u32)).into_owned(), *n));
    let rare: Vec<String> = rare.filter(|(w, n)| people.is_rare_account(w, *n)).map(|x| x.0).collect();
    people.parts.extend(rare);
    let there = best.iter().enumerate().filter(|x| *x.1 > 0);
    let files = there.map(|(k, n)| (numbers.get(k as u32).to_vec(), *n)).collect();
    Ok(Some((files, read.min(wanted.len()))))
}
impl Read {
    /// The different words of a text.
    fn read(&mut self, l: &List, text: &[u8]) -> Vec<u32> {
        let mut mine = vec![];
        if l.skip.content(&text[..text.len().min(HEAD)], text.len()).is_some() {
            return mine;
        }
        // Such a line stands at the top.
        for line in text[..text.len().min(4000)].split(|b| *b == b'\n') {
            if line.len() < 200 && line.windows(8).any(|w| w == b"opyright") {
                self.names.extend(crate::people::in_copyright(&String::from_utf8_lossy(line)));
            }
        }
        for line in text.split(|b| *b == b'\n') {
            secret::words_of(line, &mut |w| {
                self.hidden.insert(w.to_vec());
            });
        }
        words::all(text, &mut |w| mine.push(self.words.number(w)));
        self.seen.resize(self.words.len(), [0; 3]);
        mine.iter().for_each(|&k| self.seen[k as usize][0] += 1);
        crate::people::accounts(text, &mut |a, sure| {
            words::all(a, &mut |w| {
                // An address can begin in the middle of a word. Such a piece is none of the words of the text.
                if let Some(n) = self.seen.get_mut(self.words.number(w) as usize) {
                    n[if sure { 1 } else { 2 }] += 1;
                }
            });
        });
        mine.sort_unstable();
        mine.dedup();
        mine
    }
}

/// Goes through all words of a list that is one piece.
pub fn all_lives<T: Send>(
    s: &Segment,
    p: &Progress,
    look: impl Fn(&Entry, Hits) -> Option<T> + Sync,
) -> Result<Vec<T>, Error> {
    const TOGETHER: usize = 64;
    let found = each(p, s.blocks().div_ceil(TOGETHER), |todo| {
        let mut out = vec![];
        while let Some(k) = todo.next() {
            for b in k * TOGETHER..((k + 1) * TOGETHER).min(s.blocks()) {
                let all = s.hits(b)?;
                for e in s.names(b)? {
                    let hits = s.hits_of(&all, &e)?.into_iter().collect();
                    out.extend(look(&e, hits));
                }
            }
        }
        Ok(out)
    })?;
    Ok(found.into_iter().flatten().collect())
}

/// A word that is gone, or that lost most of its places with one change.
#[derive(Clone, Debug)]
struct Fall {
    word: String,
    step: u32,
    /// So many places went with this change.
    lost: i64,
    files: u32,
    gone: bool,
    /// It was at its height, and this one change took out everything.
    cut: bool,
    lived: u32,
}
/// A word that came for the first time.
#[derive(Clone, Debug)]
struct Birth {
    word: String,
    n: i64,
    now: i64,
}

/// One small picture on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Tale {
    pub words: Vec<String>,
    /// The key of its sentence in the texts of the page, or the sentence itself in English and Arabic.
    pub key: String,
    pub own: Option<(String, String)>,
}
/// The last lines of a word.
pub struct Last {
    pub word: String,
    pub path: String,
    /// Number of the first line.
    pub line: usize,
    pub lines: Vec<String>,
    /// Words that came for the first time in the same change, with their numbers after it.
    pub came: Vec<(String, i64)>,
}
#[derive(Default)]
pub struct Tales {
    pub start: Option<String>,
    pub tales: Vec<Tale>,
    pub last: Vec<Last>,
}

/// Do two names look like the old and the new one of the same thing?
fn alike(a: &str, b: &str) -> usize {
    let (x, y) = (a.to_lowercase(), b.to_lowercase());
    if x == y {
        return 3;
    }
    let small = x.len().min(y.len());
    let front = x.bytes().zip(y.bytes()).take_while(|(a, b)| a == b).count();
    let back = x.bytes().rev().zip(y.bytes().rev()).take_while(|(a, b)| a == b).count();
    if small >= 4 && (front + back >= small || front * 3 >= small * 2) {
        return 2;
    }
    let of = |s: &str| parts(s).into_iter().filter(|p| p.len() > 2).map(str::to_lowercase).collect::<HashSet<_>>();
    !of(a).is_disjoint(&of(b)) as usize
}
/// Which of the newcomers of a change may have taken the place of a word that went? The likely ones first.
fn successors<'a>(word: &str, lost: i64, births: &'a [Birth]) -> Vec<&'a Birth> {
    let mut list: Vec<(i64, &Birth)> = births
        .iter()
        .filter_map(|b| {
            let near = 100 * b.n.min(lost) / b.n.max(lost).max(1);
            // The cheap question first: one change of a large project can bring a hundred thousand words.
            if near < 20 {
                return None;
            }
            let same = alike(word, &b.word) as i64;
            // A name that has nothing in common must at least come as often as the other one went.
            (same > 0 || near >= 70 && lost >= 5).then_some((same * 100 + near, b))
        })
        .collect();
    list.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.word.cmp(&b.1.word)));
    list.into_iter().take(3).map(|x| x.1).collect()
}

/// Everything about the words that are gone, and the words that make a good first picture. `lines`: also the last lines.
pub fn tales(l: &List, s: &Segment, files: &Files, people: &People, lines: bool, p: &Progress) -> Result<Tales, Error> {
    let last_step = l.steps() as u32 - 1;
    let files_in = |w: &[u8]| files.get(w).copied().unwrap_or(0);
    enum Look {
        Fall(Fall),
        Birth(u32, Birth),
        Back(String, usize, i64),
    }
    p.start("looking for stories", s.blocks().div_ceil(64));
    let all = all_lives(s, p, |e, hits| {
        let n = files_in(&e.word);
        let word = String::from_utf8_lossy(&e.word).into_owned();
        if n == 0 || !is_name(&word) || people.parts.contains(&word) || people.hidden.contains(&word) {
            return None;
        }
        let life = Life::of(&hits);
        let first = life.first?;
        let mut out = vec![];
        if first > 0 {
            out.push(Look::Birth(first, Birth { word: word.clone(), n: hits[0].1, now: life.now }));
        }
        let low = hits.iter().min_by_key(|h| h.1).copied().unwrap_or((0, 0));
        match life.left() {
            Some(step) => {
                let lost = -hits.last().map_or(0, |h| h.1);
                let cut = lost * 10 >= life.peak.1 * 9 && life.gone.len() == 1;
                out.push(Look::Fall(Fall {
                    word: word.clone(),
                    step,
                    lost,
                    files: n,
                    gone: true,
                    cut,
                    lived: step - first,
                }));
            }
            None if -low.1 * 10 >= life.peak.1 * 6 && -low.1 >= 5 => out.push(Look::Fall(Fall {
                word: word.clone(),
                step: low.0,
                lost: -low.1,
                files: n,
                gone: false,
                cut: false,
                lived: low.0 - first,
            })),
            _ => {}
        }
        let back = life.gone.iter().filter(|g| g.1.is_some()).count();
        if back >= 2 {
            out.push(Look::Back(word, back, life.peak.1));
        }
        Some(out)
    })?;
    let mut births: HashMap<u32, Vec<Birth>> = HashMap::new();
    let mut falls = vec![];
    let mut backs = vec![];
    for x in all.into_iter().flatten() {
        match x {
            Look::Fall(f) => falls.push(f),
            Look::Birth(step, b) => births.entry(step).or_default().push(b),
            Look::Back(w, n, peak) => backs.push((n, peak, w)),
        }
    }
    let none = vec![];
    let born = |step: u32| births.get(&step).unwrap_or(&none);

    // The start: one word that one change cut off. Many files and a long life are better than many places in one file.
    let old = (last_step / 10).max(1);
    let worth = |f: &Fall| (f.lost.min(4 * f.files as i64) * (f.lived.min(10 * old) as i64 + 1), f.word.clone());
    falls.sort_by_cached_key(|f| std::cmp::Reverse(worth(f)));
    let mut out = Tales::default();
    let mut used: HashSet<u32> = HashSet::new();
    let mut cuts = falls.iter().filter(|f| f.gone && f.cut && f.lost >= 4 && f.files > 1);
    for f in cuts.by_ref() {
        // Words of the same licence or file go together. One of them is enough.
        if out.tales.iter().filter(|t| t.key == "g.cut").count() < 2 && used.insert(f.step) {
            out.start.get_or_insert(f.word.clone());
            out.tales.push(Tale { words: vec![f.word.clone()], key: "g.cut".into(), own: None });
        }
    }
    // An old name and the new one that came with the same change.
    let mut pairs = 0;
    // The best ones stand first. Behind so many of them nothing comes that a person would call a story.
    for f in falls.iter().filter(|f| f.lost >= 5 && f.files > 1).take(2000) {
        let Some(b) = successors(&f.word, f.lost, born(f.step))
            .into_iter()
            .find(|b| alike(&f.word, &b.word) > 1 && b.now > 0 && 2 * b.n >= f.lost)
        else {
            continue;
        };
        if pairs < 3 && out.tales.iter().all(|t| !t.words.contains(&f.word) && !t.words.contains(&b.word)) {
            pairs += 1;
            let words = vec![f.word.clone(), b.word.clone()];
            out.tales.push(Tale { words, key: "g.pair".into(), own: None });
        }
    }
    backs.sort_by(|a, b| b.cmp(a));
    for (_, _, w) in backs.into_iter().take(1) {
        out.tales.push(Tale { words: vec![w], key: "g.back".into(), own: None });
    }
    for w in ["TODO", "FIXME"] {
        if Life::of(&l.word(w)?).peak.1 >= 3 {
            out.tales.push(Tale { words: vec![w.into()], key: "g.notes".into(), own: None });
            break;
        }
    }

    if !lines {
        return Ok(out);
    }
    // The last lines. All words that went with the same change are looked up together.
    const LAST: usize = 4000;
    let mut gone: Vec<&Fall> = falls.iter().filter(|f| f.gone).collect();
    gone.sort_by_key(|f| std::cmp::Reverse((f.files, f.lost, f.word.clone())));
    gone.truncate(LAST);
    let mut steps: Vec<u32> = gone.iter().map(|f| f.step).collect();
    steps.sort_unstable();
    steps.dedup();
    let mut found: Vec<Last> = each(p, steps.len(), |todo| {
        let mut out = vec![];
        while let Some(k) = todo.next() {
            let mine: HashMap<&[u8], &Fall> =
                gone.iter().filter(|f| f.step == steps[k]).map(|f| (f.word.as_bytes(), *f)).collect();
            for (w, path, line, lines) in last_lines(l, steps[k], &mine)? {
                let f = mine[w.as_bytes()];
                let came =
                    successors(&f.word, f.lost, born(f.step)).into_iter().map(|b| (b.word.clone(), b.n)).collect();
                let lines = lines.iter().map(|x| people.cut_names(x)).collect();
                out.push(Last { word: w, path, line, lines, came });
            }
        }
        Ok(out)
    })?
    .into_iter()
    .flatten()
    .collect();
    found.sort_by(|a, b| a.word.cmp(&b.word));
    out.last = found;
    Ok(out)
}

type Lines = (String, String, usize, Vec<String>);
/// The lines in which these words stood one change before `step`, from the best file.
fn last_lines(l: &List, step: u32, wanted: &HashMap<&[u8], &Fall>) -> Result<Vec<Lines>, Error> {
    let mut r = l.repo.reader(1 << 24)?;
    let mut tree = |s: u32| -> Result<Oid, Error> { Ok(l.repo.commit(&mut r, &l.id(s as usize))?.tree) };
    let trees = vec![(Some(tree(step - 1)?), tree(step)?)];
    let mut w = walk(&l.repo, &Line { steps: vec![], trees, cut: false }, l.skip, l.area(), &Progress::new(1))?;
    w.without(&l.out_at(step));
    let mut went: Vec<_> = w.events.iter().filter(|e| e.n < 0).collect();
    // Real code first, then the shorter path.
    went.sort_by_key(|e| {
        let path = &w.paths[e.path as usize];
        (!by_hand(path), path.matches('/').count(), path)
    });
    let mut out: Vec<Lines> = vec![];
    let mut done: HashSet<Vec<u8>> = HashSet::new();
    for e in went {
        if done.len() == wanted.len() {
            break;
        }
        let (_, text) = r.object(e.blob)?;
        if l.skip.content(&text[..text.len().min(HEAD)], text.len()).is_some() {
            continue;
        }
        let mut here: Vec<Vec<u8>> = vec![];
        words::all(&text, &mut |w| {
            if wanted.contains_key(w) && !done.contains(w) {
                done.insert(w.to_vec());
                here.push(w.to_vec());
            }
        });
        if here.is_empty() {
            continue;
        }
        let lines: Vec<&[u8]> = text.split(|b| *b == b'\n').collect();
        for word in here {
            let name = String::from_utf8_lossy(&word).into_owned();
            let needle = Needle::new(&name);
            let mut at = None;
            needle.places(&text, 0, text.len(), &mut |p| {
                at.get_or_insert(p);
            });
            let Some(at) = at else { continue };
            let k = text[..at].iter().filter(|b| **b == b'\n').count();
            let from = k.saturating_sub(1);
            let show = (from..(k + 3).min(lines.len())).map(|n| {
                let line = secret::line(String::from_utf8_lossy(lines[n]).trim_end());
                if n == k {
                    around(&line, &name)
                } else {
                    cut(&line, 110)
                }
            });
            let show = show.collect();
            out.push((name, secret::plain(&w.paths[e.path as usize]), from + 1, show));
        }
    }
    Ok(out)
}
/// A long line, moved so that the word is seen.
fn around(s: &str, word: &str) -> String {
    let front = s.find(word).map_or(0, |at| s[..at].chars().count());
    if front + word.chars().count() < 105 {
        return cut(s, 110);
    }
    format!("…{}", cut(&s.chars().skip(front - 40).collect::<String>(), 109))
}
fn cut(s: &str, most: usize) -> String {
    if s.chars().count() > most {
        s.chars().take(most - 1).collect::<String>() + "…"
    } else {
        s.to_string()
    }
}

/// Does a word stand in files that are not counted?
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Still {
    /// Everything was looked at.
    Nowhere,
    /// How often, and in which file most. No number: not everything could be looked at.
    There(Option<i64>, String),
    /// Nobody can say it: these files are too large, or not on this computer.
    Unknown,
}
/// A word that came with a merged branch and went before the merge, or was left behind by it. Or one of a branch or a
/// version that is not merged.
#[derive(Clone, Debug)]
pub struct OnBranch {
    pub came: Step,
    pub left: Option<Step>,
    pub open: Option<Open>,
}
/// A branch or a version that is not merged into the one that was asked about.
#[derive(Clone, Debug)]
pub struct Open {
    /// As `--tip` takes it.
    pub name: String,
    /// So often it stands at its end, in files that are counted.
    pub now: i64,
}
/// A word that stood only in files that are not counted.
#[derive(Clone, Debug)]
pub struct Outside {
    pub first: u32,
    pub left: Option<u32>,
    pub now: i64,
    pub path: String,
}
/// What the repository knows about a word that the counted files of the main line never held.
#[derive(Clone, Debug, Default)]
pub struct Elsewhere {
    pub branch: Option<OnBranch>,
    /// All branches were searched, merged or not, or there are none.
    pub branches_searched: bool,
    /// There are branches or versions that are not merged.
    pub open_branches: bool,
    pub outside: Option<Outside>,
    /// The files that are not counted were searched in all their versions, or there are none.
    pub outside_searched: bool,
}
impl Elsewhere {
    /// Only then may somebody say "never".
    pub fn all(&self) -> bool {
        self.branches_searched && self.outside_searched
    }
}

/// The change that brought a word to a branch and the one that took it away. A merge is only named when no other change
/// did it: then somebody wrote into the merge itself.
fn on_branch(hits: &[(Step, i64)]) -> Option<OnBranch> {
    let first = |merge: bool| hits.iter().find(|h| h.1 > 0 && h.0.merge == merge);
    let last = |merge: bool| hits.iter().rev().find(|h| h.1 < 0 && h.0.merge == merge);
    let came = first(false).or_else(|| first(true))?.0.clone();
    Some(OnBranch { came, left: last(false).or_else(|| last(true)).map(|h| h.0.clone()), open: None })
}

/// More commits than that are only searched when somebody asks for it (`--commits`).
const MOST_COMMITS: usize = 100_000;
/// More versions of files that are not counted than that are not searched.
const MOST_VERSIONS: usize = 200_000;

impl List {
    fn state(&self, step: u32) -> Result<Line, Error> {
        let mut r = self.repo.reader(1 << 24)?;
        let tree = self.repo.commit(&mut r, &self.id(step as usize))?.tree;
        Ok(Line { steps: vec![], trees: vec![(None, tree)], cut: false })
    }
    /// Gives every text file of a state that is not counted. Without this, "gone" could be said of a word that anybody
    /// finds with a simple search. `now`: only what this state alone leaves out, as [`List::check`] counts; else also
    /// files that are left out for their whole stay because of another version.
    /// `false`: not everything could be read, so nobody may say anything.
    pub fn uncounted(&self, step: u32, now: bool, give: &mut dyn FnMut(&str, &[u8])) -> Result<bool, Error> {
        // The kernel of Linux has half a gigabyte of such files: lists of registers that a program wrote.
        const MOST: usize = 1 << 30;
        let line = self.state(step)?;
        let mut r = self.repo.reader(1 << 24)?;
        let one = Progress::new(1);
        let out = self.out_at(step);
        let counted = walk(&self.repo, &line, self.skip, self.area(), &one)?;
        let by_name: HashSet<&str> = counted.events.iter().map(|e| counted.paths[e.path as usize].as_str()).collect();
        // The same state with every file in it, except those that are not on this computer.
        let every = Skip(0).also(Reason::Missing);
        let all = walk(&self.repo, &line, every, Area::only(&self.only), &one)?;
        let mut size = 0;
        for e in &all.events {
            let path = &all.paths[e.path as usize];
            if by_name.contains(path.as_str()) && !out.contains(path) {
                continue;
            }
            let (_, text) = r.object(e.blob)?;
            let fine = by_name.contains(path.as_str())
                && self.skip.content(&text[..text.len().min(HEAD)], text.len()).is_none();
            if now && fine || text[..text.len().min(8000)].contains(&0) {
                continue;
            }
            size += text.len();
            if size > MOST {
                return Ok(false);
            }
            give(path, &text);
        }
        Ok(all.left.is_empty())
    }
    /// The same for one question, at the newest state.
    pub fn still(&self, needle: &Needle) -> Result<Still, Error> {
        self.outside_at(needle, self.steps() as u32 - 1, false)
    }
    pub(crate) fn outside_at(&self, needle: &Needle, step: u32, now: bool) -> Result<Still, Error> {
        let mut found: Option<(i64, i64, String)> = None;
        let whole = self.uncounted(step, now, &mut |path, text| {
            let n = needle.count(text);
            if n > 0 {
                let x = found.get_or_insert((0, 0, String::new()));
                x.0 += n;
                if n > x.1 {
                    (x.1, x.2) = (n, path.to_string());
                }
            }
        })?;
        Ok(match found {
            Some((n, _, path)) => Still::There(whole.then_some(n), path),
            None if whole => Still::Nowhere,
            None => Still::Unknown,
        })
    }
    /// How often it stands in the newest state when each file is judged as it is now, as [`List::check`] does.
    /// `counted`: the number at the end of its life.
    pub fn now_alone(&self, needle: &Needle, counted: i64) -> Result<i64, Error> {
        let last = self.steps() as u32 - 1;
        let out: Vec<String> = self.out_at(last).into_iter().collect();
        if out.is_empty() {
            return Ok(counted);
        }
        let w = walk(&self.repo, &self.state(last)?, self.skip, Area::only(&out), &Progress::new(1))?;
        let mut r = self.repo.reader(1 << 24)?;
        let mut n = counted;
        for e in &w.events {
            let (_, text) = r.object(e.blob)?;
            if self.skip.content(&text[..text.len().min(HEAD)], text.len()).is_none() {
                n += needle.count(&text);
            }
        }
        Ok(n)
    }

    /// Looks for a word that the main line never held in its counted files: on merged branches, and in the files that
    /// are not counted, in all their versions. "It was tried once and thrown away" is worth more than "never".
    pub fn elsewhere(&self, needle: &Needle, p: &Progress) -> Result<Elsewhere, Error> {
        let mut e = Elsewhere { branches_searched: true, outside_searched: true, ..Default::default() };
        let mut side = None;
        let mut known: HashSet<Oid> = (0..self.steps()).map(|k| self.id(k)).collect();
        if (0..self.steps()).any(|k| self.step(k).merge) {
            match all_commits(&self.repo, self.tip, true, MOST_COMMITS)? {
                None => e.branches_searched = false,
                Some(line) => {
                    // Every commit is asked for once; those of the main line are known already.
                    let (steps, trees): (Vec<Step>, Vec<_>) =
                        line.steps.into_iter().zip(line.trees).filter(|x| known.insert(x.0.id)).unzip();
                    let line = Line { steps, trees, cut: line.cut };
                    let (hits, left) = self.commits_of(&line, needle, p)?;
                    e.branch = on_branch(&hits);
                    if e.branch.is_none() && !left.is_empty() {
                        // Perhaps in a file that is not counted there. When it came to the main line, too, that one is
                        // told below.
                        side = Some((line, left));
                    }
                }
            }
        }
        let left = self.left();
        if !left.is_empty() {
            let (hits, all) = self.in_left(&self.line()?, &left, needle, p)?;
            e.outside_searched = all;
            if let Some(hits) = hits {
                let life = Life::of(&hits);
                if let Some(first) = life.first {
                    let there = life.left().map_or(self.steps() as u32 - 1, |s| s - 1);
                    let path = match self.outside_at(needle, there, false)? {
                        Still::There(_, path) => path,
                        _ => String::new(),
                    };
                    e.outside = Some(Outside { first, left: life.left(), now: life.now, path });
                }
            }
        }
        if let Some((line, left)) = side.filter(|_| e.outside.is_none()) {
            let (hits, all) = self.in_left(&line, &left, needle, p)?;
            e.branches_searched = all;
            e.branch = hits.and_then(|h| on_branch(&of_steps(&line, h)));
        }
        if e.branch.is_none() && e.outside.is_none() && e.branches_searched {
            // Commits that cannot be read on a branch of somebody else do not spoil the whole answer.
            match self.on_open_branches(needle, &known, &mut e, p) {
                Err(Error::Git(_) | Error::Partial(_)) => e.branches_searched = false,
                x => x?,
            }
        }
        Ok(e)
    }
    /// The last look before somebody says "never": branches and versions that are not merged. `known`: everything that is.
    fn on_open_branches(
        &self,
        needle: &Needle,
        known: &HashSet<Oid>,
        e: &mut Elsewhere,
        p: &Progress,
    ) -> Result<(), Error> {
        let (mut names, whole) = branches(&self.repo)?;
        names.retain(|n| !known.contains(&n.1));
        e.open_branches = !names.is_empty();
        e.branches_searched = whole;
        if names.is_empty() {
            return Ok(());
        }
        let tips: Vec<Oid> = names.iter().map(|n| n.1).collect();
        let Some((line, from)) = commits_from(&self.repo, &tips, known, true, MOST_COMMITS)? else {
            e.branches_searched = false;
            return Ok(());
        };
        let (hits, left) = self.commits_of(&line, needle, p)?;
        let mut found = on_branch(&hits);
        if found.is_none() && !left.is_empty() {
            let (hits, all) = self.in_left(&line, &left, needle, p)?;
            e.branches_searched &= all;
            found = hits.and_then(|h| on_branch(&of_steps(&line, h)));
        }
        let Some(mut b) = found else { return Ok(()) };
        let (name, tip) = &names[from[&b.came.id]];
        let now = self.count_in(self.repo.commit(&mut self.repo.reader(1 << 20)?, tip)?.tree, needle, p)?;
        if now > 0 {
            // Another branch may have taken it out. Here it stands.
            b.left = None;
        }
        b.open = Some(Open { name: short_name(&self.repo, name, *tip), now });
        e.branch = Some(b);
        Ok(())
    }
    /// Searches these files, which are not counted, in all versions that the steps of a line brought. `None`: they are too
    /// many. The second answer: everything could be searched.
    fn in_left(
        &self,
        line: &Line,
        left: &[Left],
        needle: &Needle,
        p: &Progress,
    ) -> Result<(Option<Hits>, bool), Error> {
        let mut paths: Vec<String> = left.iter().map(|l| l.path.clone()).collect();
        paths.sort();
        paths.dedup();
        let every = Skip(0).also(Reason::Missing);
        let walked = walk(&self.repo, line, every, Area::only(&paths), p)?;
        if walked.events.len() > MOST_VERSIONS {
            return Ok((None, false));
        }
        let all = walked.left.is_empty();
        let task = Task { needle: Some(needle), ..Task::new(every.also(Reason::Binary)) };
        Ok((Some(count(self.repo.store()?, walked, task, p)?.needle()), all))
    }
    /// Words that stood as a password or a key in any line of any version that is counted.
    pub fn secret_words(&self, p: &Progress) -> Result<HashSet<Vec<u8>>, Error> {
        let walked = walk(&self.repo, &self.line()?, self.skip, self.area(), p)?;
        let c = count(self.repo.store()?, walked, Task { secrets: true, ..Task::new(self.skip) }, p)?;
        Ok(c.parts.into_iter().flat_map(|x| x.secrets).collect())
    }

    /// Words that came for the first time with the change in which this one went. git has no question for that.
    pub fn successors(&self, word: &str, step: u32, lost: i64, p: &Progress) -> Result<Vec<(String, i64)>, Error> {
        let births: Vec<Birth> = self
            .born(step, p)?
            .into_iter()
            .filter(|b| is_name(&b.0))
            // How often it is there now plays no part in the choice.
            .map(|(word, n)| Birth { word, n, now: 0 })
            .collect();
        Ok(successors(word, lost, &births).into_iter().map(|b| (b.word.clone(), b.n)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_took_its_place() {
        let b = |word: &str, n| Birth { word: word.into(), n, now: n };
        let births = [b("fetchUser", 40), b("Header", 41), b("getUserById", 3), b("tiny", 1), b("isdigits", 128)];
        let names = |w: &str, lost| successors(w, lost, &births).iter().map(|b| b.word.as_str()).collect::<Vec<_>>();
        assert_eq!(names("getUser", 42), ["fetchUser", "Header"]);
        assert_eq!(names("isdigit", 128), ["isdigits"]);
        assert_eq!(names("nothing", 2), [""; 0]);
    }
    #[test]
    fn the_word_is_seen() {
        let long = format!("{} target {}", "x ".repeat(200), "y ".repeat(200));
        let s = around(&long, "target");
        assert!(s.contains("target") && s.starts_with('…') && s.ends_with('…') && s.chars().count() <= 111, "{s}");
        assert_eq!(around("a target", "target"), "a target");
    }
    #[test]
    fn what_people_write() {
        assert!(by_hand("src/isbn.py") && by_hand("README") && !by_hand("tests/isbn.py") && !by_hand("a/Data/x.py"));
        assert!(!by_hand("stdnum/oui.dat") && !by_hand("src/a.test.js") && by_hand("latest/contest.py"));
        assert!(is_name("useEffect") && is_name("كلمة") && !is_name("a1b2c3d4") && !is_name("x1") && !is_name("3des"));
        assert!(is_name("SHA3_256") && is_name("sha256") && is_name("HTTP2") && !is_name("QZK12RNSP6P6"));
    }
}
