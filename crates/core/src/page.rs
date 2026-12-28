//! The whole history in one small file that a page can read without a server.
//!
//! ```text
//! 16 bytes   "grepback page 2\n"
//! 4 bytes    length of the head, lowest byte first
//! head       JSON: name, rules, where the blocks lie
//! blocks     each one squeezed by itself (RFC 1951, "deflate-raw" in browsers)
//! ```
//!
//! A page that is one file holds everything. A page on the web gets the same blocks in several files ([`make_parts`]) and
//! loads only those that it needs.
//! The numbers are those of the list, change by change. The names of the authors, addresses and things that look like a
//! key do not get into this file.

use crate::ask::Life;
use crate::deflate::deflate;
use crate::index::{join, Segment};
use crate::json::Json;
use crate::list::List;
use crate::people::People;
use crate::story::{self, Files, Last, Tale, Tales};
use crate::version::{self, Version};
use crate::walk::branches;
use crate::{day, each, pack, secret, words, Error, Progress};
use grepback_git::hash::sha256;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const MAGIC: &[u8; 16] = b"grepback page 2\n";
pub const FORM: i64 = 2;
/// Bytes of a block before it is squeezed. In parts a word waits for its whole block, also on a phone network, so they are
/// smaller there.
const BLOCK: usize = 48 << 10;
const PART_BLOCK: usize = 24 << 10;
/// One of so many blocks is squeezed to guess how large all of them become.
const TASTE: usize = 32;
const STEPS: usize = 256;
/// Bytes of a file of a page in parts. A word can need three of them: its own, the next one, and the one with its last
/// lines. The steps are loaded all together, so their files may be larger.
const FILE: usize = 128 << 10;
const STEP_FILE: usize = 1 << 20;
/// For so many versions a page in parts says what came and what went.
const VERSIONS: usize = 12;
/// A password stands in few places at once. What stands there more often is a word like `sha256`.
const RARE: i64 = 5;

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub name: String,
    /// Where the project can be seen.
    pub url: Option<String>,
    /// Where a commit can be seen, with `{commit}` in it.
    pub link: Option<String>,
    /// The words with which the page starts. Empty: it looks for a good one.
    pub start: Vec<String>,
    /// Small pictures that somebody wrote a sentence for. Empty: it looks for some.
    pub tales: Vec<Tale>,
    /// For a page about a project of somebody else: no messages, no lines, no words that came in the same change.
    pub public: bool,
    /// The licence of the project, as the page shows it.
    pub licence: Option<String>,
    /// The file must not be larger than this. Rare words are left out first, and the head says so.
    pub most: usize,
    /// Words that never stood there so often at the same time are left out. 0 and 1: every word stays.
    pub least: usize,
}

/// The order of words in the file: upper and lower case side by side.
pub fn key(w: &str) -> Vec<u8> {
    let mut k: String = w.chars().flat_map(char::to_lowercase).collect();
    k.push('\0');
    k += w;
    k.into_bytes()
}

/// Everything that a page shows, before it is written down.
struct Page {
    words: Words,
    steps: Vec<Vec<u8>>,
    versions: Vec<Version>,
    start: Vec<String>,
    tales: Vec<Tale>,
    /// Words that are gone, but still stand in files that are not counted: how often, and where most of them.
    still: BTreeMap<String, (i64, String)>,
    /// All of these files could be read.
    whole: bool,
    last: Vec<Last>,
    min_peak: usize,
    /// All changes, those of side branches with them.
    changes: usize,
    /// Nothing was ever merged, but there are branches or versions beside the main line. The page did not look at them, so
    /// it may not say "never". (Where something was merged, it does not say it anyway.)
    unmerged: bool,
}

/// `parts`: smaller blocks, and what came and what went since each of the newest versions.
fn gather(l: &List, o: &Options, p: &Progress, parts: bool) -> Result<Page, Error> {
    let dates = l.dates();
    // One piece is easier to read than many. A cut one is made whole, too.
    let temp = l.folder.join(format!("{}.half", crate::list::new_name()));
    let joined;
    let s: &Segment = match &l.pieces[..] {
        [] => return Err(Error::Question("there is nothing to show yet".into())),
        [(s, keep)] if *keep == s.steps() => s,
        many => {
            join(&temp, &many.iter().map(|(s, k)| (s, *k)).collect::<Vec<_>>())?;
            joined = Segment::open(&temp);
            let _ = std::fs::remove_file(&temp);
            joined.as_ref().map_err(Clone::clone)?
        }
    };
    if s.words == 0 {
        return Err(Error::Question("no word was ever counted here, so there is nothing to show".into()));
    }
    p.start("looking at the people", 1);
    let mut people = People::of(&l.repo, l.tip)?;
    let tags = l.tags()?;
    let last = l.steps() as u32 - 1;
    // The newest state, and up to 23 older ones: at the versions, or evenly over the time.
    let mut looks: Vec<u32> = if tags.is_empty() {
        (1..24).map(|k| (last as u64 * k / 24) as u32).collect()
    } else {
        (0..23).map(|k| tags[tags.len() * k / 23].step).collect()
    };
    looks.push(last);
    looks.sort_unstable();
    looks.dedup();
    // The page says what went since each of the newest versions, so they are read in any case.
    let versions = version::best(&tags);
    let newest = &versions[versions.len().saturating_sub(VERSIONS)..];
    let mut wanted: Vec<u32> = newest.iter().map(|v| v.step).filter(|s| *s < last).collect();
    wanted.push(last);
    let (files, read) = story::files_at(l, &wanted, &looks, &mut people, p)?.map_or((None, 0), |x| (Some(x.0), x.1));
    // Words that stood as a password somewhere. A common word that somebody once took as a password stays.
    p.start("looking for passwords", 1);
    for w in l.secret_words(p)? {
        if let Some((_, hits)) = s.find(&w)? {
            if Life::of(&hits).peak.1 <= RARE {
                people.hidden.insert(String::from_utf8_lossy(&w).into_owned());
            }
        }
    }
    people.hidden.retain(|w| s.find(w.as_bytes()).is_ok_and(|x| x.is_some_and(|x| Life::of(&x.1).peak.1 <= RARE)));
    // What looks like a password starts no page, whoever asked for it.
    let fine = |w: &String| !secret::is_secret(w) && !people.hidden.contains(w);
    // Whoever brings the first words and the stories along needs no search for them. It takes long in a large history.
    let search = !o.public || o.tales.is_empty() || !o.start.iter().any(fine);
    let t = match &files {
        Some(f) if search => story::tales(l, s, f, &people, !o.public, p)?,
        _ => Tales::default(),
    };
    let start: Vec<String> = if o.start.iter().any(fine) {
        o.start.iter().filter(|w| fine(w)).cloned().collect()
    } else {
        vec![match t.start {
            Some(w) => w,
            None => most_used(s, files.as_ref(), &people, p)?,
        }]
    };
    let known = |t: &&Tale| t.words.iter().all(|w| fine(w) && s.find(w.as_bytes()).is_ok_and(|x| x.is_some()));
    let tales: Vec<Tale> = if o.tales.is_empty() { &t.tales } else { &o.tales }.iter().filter(known).cloned().collect();

    // Somebody chose these words, so they are no names, although an author may be called Rust.
    if o.public {
        o.start.iter().chain(o.tales.iter().flat_map(|t| &t.words)).for_each(|w| {
            people.parts.remove(w);
        });
    }

    // Words that are gone from the files that are counted, but not from the others.
    let gone: HashSet<Vec<u8>> = story::all_lives(s, p, |e, _| {
        let word = String::from_utf8_lossy(&e.word);
        (e.now == 0 && !secret::is_secret(&word) && !people.hidden.contains(word.as_ref())).then(|| e.word.clone())
    })?
    .into_iter()
    .collect();
    let mut still: BTreeMap<Vec<u8>, (i64, i64, String)> = BTreeMap::new();
    let whole = l.uncounted(last, false, &mut |path, text| {
        let mut here: HashMap<&[u8], i64> = HashMap::new();
        words::all(text, &mut |w| {
            if let Some(w) = gone.get(w) {
                *here.entry(w).or_default() += 1;
            }
        });
        for (w, n) in here {
            let x = still.entry(w.to_vec()).or_default();
            x.0 += n;
            if n > x.1 {
                (x.1, x.2) = (n, path.to_string());
            }
        }
    })?;
    // What stands in these files is no text for a page. Only how often a word is there, and the name of the file.
    let still = still.into_iter().map(|(w, (n, _, path))| {
        // 0: it stands there, but not all of these files could be read, so there is no number.
        (String::from_utf8_lossy(&w).into_owned(), (if whole { n } else { 0 }, secret::plain(&path)))
    });
    let still = still.collect();

    let unmerged = if (0..l.steps()).any(|k| l.step(k).merge) {
        false
    } else {
        let main: HashSet<_> = (0..l.steps()).map(|k| l.id(k)).collect();
        let (all, whole) = branches(&l.repo)?;
        !whole || all.iter().any(|b| !main.contains(&b.1))
    };
    let steps = step_blocks(l, &dates, (!o.public).then_some(&people), p)?;
    // Of a version that nobody has read the page does not say what went since then.
    let known = if read == wanted.len() { newest.len() } else { read.saturating_sub(1) };
    let newest = if parts { &versions[versions.len() - known.min(newest.len())..] } else { &[] };
    let block = if parts { PART_BLOCK } else { BLOCK };
    let all = all_words(s, files.as_ref(), &people, o.least, newest, p)?;
    let room = o.most.saturating_sub(steps.iter().map(Vec::len).sum());
    let mut min_peak = o.least.max(1);
    // Squeezing is the long part of the work. So a few blocks tell first how small they become, and a guess that was wrong
    // is made right with what was seen.
    let mut seen = squeeze(&all, min_peak, block, TASTE, p)?;
    loop {
        min_peak = least_that_fits(&all, min_peak, room, seen.raw, seen.size());
        let made = squeeze(&all, min_peak, block, 1, p)?;
        if made.size() > room && min_peak < 1 << 20 {
            min_peak += 1;
            seen = made;
            continue;
        }
        let words = Words::of(all, made.blocks, min_peak, newest.len());
        let last = t.last;
        let changes = people.changes;
        return Ok(Page { words, steps, versions, start, tales, still, whole, last, min_peak, changes, unmerged });
    }
}

/// The part of the head that both forms share.
fn head(j: &mut Json, x: &Page, l: &List, o: &Options) {
    let dates = l.dates();
    j.key("form").number(FORM).key("name").text(&secret::plain(&o.name));
    j.key("public").yes(o.public);
    for (k, v) in [("url", &o.url), ("link", &o.link), ("licence", &o.licence)] {
        j.key(k);
        match v {
            Some(s) => j.text(s),
            None => j.null(),
        };
    }
    j.key("tip").text(&l.tip.hex(l.repo.kind)).key("steps").number(l.steps() as i64);
    // The steps are those of the main line. Where something was merged there are more changes than steps.
    if x.changes > l.steps() {
        j.key("all_changes").number(x.changes as i64);
    }
    j.key("from").text(&day::text(dates[0])).key("to").text(&day::text(dates[dates.len() - 1]));
    j.key("history_complete").yes(!l.cut());
    // Things that the page must say, because its numbers do not show them.
    j.key("uncounted_read").yes(x.whole).key("future").number(l.from_the_future() as i64);
    j.key("replaced").yes(l.repo.replaced > 0 || l.repo.grafts);
    if x.unmerged {
        j.key("unmerged").yes(true);
    }
    j.key("only").list(|j| {
        l.only.iter().for_each(|x| {
            j.text(&secret::plain(x));
        })
    });
    j.key("words").number(x.words.count as i64);
    // Words that were never there so often at the same time are not in this file.
    j.key("min_peak").number(x.min_peak as i64).key("hidden_keys").number(x.words.hidden as i64);
    j.key("start").list(|j| {
        x.start.iter().take(3).for_each(|w| {
            j.text(&secret::word(w));
        })
    });
    j.key("tales").list(|j| {
        for t in &x.tales {
            j.object(|j| {
                j.key("w").list(|j| {
                    t.words.iter().take(3).for_each(|w| {
                        j.text(&secret::word(w));
                    })
                });
                match &t.own {
                    Some((en, ar)) => j.key("en").text(en).key("ar").text(ar),
                    None => j.key("key").text(&t.key),
                };
            });
        }
    });
    j.key("tags").list(|j| {
        for v in &x.versions {
            j.list(|j| {
                j.number(v.step as i64).text(&v.name);
                if v.beside {
                    j.number(1);
                }
            });
        }
    });
    j.key("left").list(|j| {
        for x in l.left() {
            j.list(|j| {
                j.text(&secret::plain(&x.path)).text(x.reason.key()).number(x.now() as i64);
            });
        }
    });
}

/// The last lines, and where words that are gone still stand.
fn more<'a>(
    still: impl Iterator<Item = (&'a String, &'a (i64, String))>,
    last: impl Iterator<Item = &'a Last>,
) -> String {
    let mut more = Json::default();
    more.object(|j| {
        j.key("still").object(|j| {
            for (w, (n, path)) in still {
                j.key(w).list(|j| {
                    j.number(*n).text(path);
                });
            }
        });
        j.key("last").object(|j| {
            for x in last {
                j.key(&x.word).list(|j| {
                    j.text(&x.path).number(x.line as i64);
                    j.list(|j| {
                        x.lines.iter().for_each(|s| {
                            j.text(s);
                        })
                    });
                    j.list(|j| {
                        for (w, n) in &x.came {
                            j.list(|j| {
                                j.text(w).number(*n);
                            });
                        }
                    });
                });
            }
        });
    });
    more.out
}

/// The page as one file.
pub fn make(l: &List, o: &Options, p: &Progress) -> Result<Vec<u8>, Error> {
    let x = gather(l, o, p, false)?;
    let more = deflate(more(x.still.iter(), x.last.iter()).as_bytes());
    let mut j = Json::default();
    j.object(|j| {
        head(j, &x, l, o);
        let mut at = 0;
        let mut place = |j: &mut Json, b: &[u8]| {
            j.number(at as i64).number(b.len() as i64);
            at += b.len();
        };
        j.key("word_blocks").list(|j| {
            for b in &x.words.blocks {
                j.list(|j| place(j.text(&String::from_utf8_lossy(&b.first)), &b.data));
            }
        });
        j.key("steps_per_block").number(STEPS as i64);
        j.key("step_blocks").list(|j| {
            for b in &x.steps {
                j.list(|j| place(j, b));
            }
        });
        j.key("last_block").list(|j| place(j, &more));
    });
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&(j.out.len() as u32).to_le_bytes());
    out.extend_from_slice(j.out.as_bytes());
    x.words.blocks.iter().for_each(|b| out.extend_from_slice(&b.data));
    x.steps.iter().for_each(|b| out.extend_from_slice(b));
    out.extend_from_slice(&more);
    Ok(out)
}

/// The files of a page in parts: blocks behind each other.
#[derive(Default)]
struct Parts {
    files: Vec<(String, Vec<u8>)>,
}
impl Parts {
    /// Puts these blocks into files of at most `most` bytes, or one block. Those of `alone` get a file for themselves.
    /// Where each one lies: file, place, length.
    fn put<'a>(
        &mut self,
        letter: char,
        blocks: impl Iterator<Item = &'a [u8]>,
        most: usize,
        alone: &[usize],
    ) -> Vec<[usize; 3]> {
        let mut places = vec![];
        let mut now: Vec<u8> = vec![];
        for (k, b) in blocks.enumerate() {
            let cut = alone.contains(&k) || k > 0 && alone.contains(&(k - 1));
            if !now.is_empty() && (cut || now.len() + b.len() > most) {
                self.end(letter, std::mem::take(&mut now));
            }
            places.push([self.files.len(), now.len(), b.len()]);
            now.extend_from_slice(b);
        }
        if !now.is_empty() {
            self.end(letter, now);
        }
        places
    }
    fn end(&mut self, letter: char, data: Vec<u8>) {
        let sum: String = sha256(&data)[..8].iter().map(|b| format!("{b:02x}")).collect();
        self.files.push((format!("{letter}-{sum}"), data));
    }
}

/// The page in parts, for the web: names and contents of the files `head.json` and `NAME.bin`. A name is one letter
/// (`s` steps, `w` words, `l` last lines) and the first 16 digits of the SHA-256 of the content, so an old and a new part
/// are never mixed. The head is that of form 2 with `"parts":true`; `samples/parts` shows one, `tools/parts.py` reads,
/// makes and compares them.
pub fn make_parts(l: &List, o: &Options, p: &Progress) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let x = gather(l, o, p, true)?;
    // The last lines in the order of the words, so that one rule finds both.
    let last: HashMap<&String, &Last> = x.last.iter().map(|l| (&l.word, l)).collect();
    let mut names: Vec<(Vec<u8>, &String)> =
        x.still.keys().chain(x.last.iter().map(|l| &l.word)).map(|w| (key(w), w)).collect();
    names.sort_unstable();
    names.dedup();
    let mut groups: Vec<&[(Vec<u8>, &String)]> = vec![];
    let (mut from, mut size) = (0, 0);
    let one = |w: &String| more(x.still.get_key_value(w).into_iter(), last.get(w).copied().into_iter()).len();
    for (k, (_, w)) in names.iter().enumerate() {
        size += one(w);
        if size > PART_BLOCK || k + 1 == names.len() {
            groups.push(&names[from..=k]);
            (from, size) = (k + 1, 0);
        }
    }
    let lines: Vec<Vec<u8>> = groups
        .iter()
        .map(|g| {
            let still = g.iter().filter_map(|w| x.still.get_key_value(w.1));
            deflate(more(still, g.iter().filter_map(|w| last.get(w.1).copied())).as_bytes())
        })
        .collect();

    let mut parts = Parts::default();
    let steps = parts.put('s', x.steps.iter().map(Vec::as_slice), STEP_FILE, &[]);
    // The first picture must not wait for the neighbours of its words.
    let start: Vec<Vec<u8>> = x.start.iter().take(3).map(|w| key(w)).collect();
    let first = |firsts: Vec<&[u8]>| -> Vec<usize> {
        start.iter().filter_map(|w| firsts.partition_point(|b| *b <= &w[..]).checked_sub(1)).collect()
    };
    let alone = first(x.words.blocks.iter().map(|b| b.sign.as_slice()).collect());
    let words = parts.put('w', x.words.blocks.iter().map(|b| b.data.as_slice()), FILE, &alone);
    let mut before: &[u8] = &[];
    let signs: Vec<Vec<u8>> = groups
        .iter()
        .map(|g| {
            let s = sign(before, &g[0].0);
            before = &g[g.len() - 1].0;
            s
        })
        .collect();
    let alone = first(signs.iter().map(Vec::as_slice).collect());
    let lines = parts.put('l', lines.iter().map(Vec::as_slice), FILE, &alone);
    let mut j = Json::default();
    let three = |j: &mut Json, x: &[usize; 3]| {
        x.iter().for_each(|n| {
            j.number(*n as i64);
        })
    };
    let found = |j: &mut Json, first: &[u8], x: &[usize; 3]| {
        j.list(|j| three(j.text(&String::from_utf8_lossy(first)), x));
    };
    j.object(|j| {
        head(j, &x, l, o);
        j.key("parts").yes(true);
        j.key("files").list(|j| {
            parts.files.iter().for_each(|f| {
                j.text(&f.0);
            })
        });
        j.key("word_blocks").list(|j| x.words.blocks.iter().zip(&words).for_each(|(b, x)| found(j, &b.sign, x)));
        j.key("steps_per_block").number(STEPS as i64);
        j.key("step_blocks").list(|j| {
            for x in &steps {
                j.list(|j| three(j, x));
            }
        });
        j.key("last_blocks").list(|j| signs.iter().zip(&lines).for_each(|(s, x)| found(j, s, x)));
        j.key("since").list(|j| {
            let newest = &x.versions[x.versions.len() - x.words.since.len()..];
            for (v, [came, gone]) in newest.iter().zip(&x.words.since) {
                j.list(|j| {
                    j.number(v.step as i64).text(&v.name);
                    for (list, all) in [came, gone] {
                        j.list(|j| {
                            for (w, n, files) in list {
                                j.list(|j| {
                                    j.text(w).number(*n).number(*files as i64);
                                });
                            }
                        });
                        j.number(*all as i64);
                    }
                    if v.beside {
                        j.number(1);
                    }
                });
            }
        });
    });
    let mut out = vec![("head.json".to_string(), (j.out + "\n").into_bytes())];
    // Two files with the same content are one file.
    let mut seen = HashSet::new();
    let files = parts.files.into_iter().filter(|f| seen.insert(f.0.clone()));
    out.extend(files.map(|(name, data)| (name + ".bin", data)));
    Ok(out)
}

/// For a project in which nothing ever went: the long name that stands in most files.
fn most_used(s: &Segment, files: Option<&Files>, people: &People, p: &Progress) -> Result<String, Error> {
    let all = story::all_lives(s, p, |e, hits| {
        let w = String::from_utf8_lossy(&e.word).into_owned();
        let n = files.map_or(1, |f| f.get(&e.word).copied().unwrap_or(0)) as i64;
        let known = people.parts.contains(&w) || people.hidden.contains(&w);
        let good = story::is_name(&w) && w.chars().count() > 5 && !known;
        (good && n > 0).then(|| (n * (hits.len() as i64).min(40), w))
    })?;
    Ok(all.into_iter().max().map_or("TODO".into(), |x| x.1))
}

/// The words of a page.
struct Words {
    blocks: Vec<Block>,
    count: usize,
    /// So many words look like a key or a password and are not in it.
    hidden: usize,
    /// For each version that was asked for: what came for the first time after it, and what went.
    since: Vec<[(Top, usize); 2]>,
}
struct Block {
    /// The key of the first word.
    first: Vec<u8>,
    /// The shortest beginning of it that stands behind every word of the block before. It finds the block as well, and a
    /// page with ten thousand blocks loads all of these signs before its first picture.
    sign: Vec<u8>,
    data: Vec<u8>,
}
/// The first words of a list, each with a number and the number of its files.
type Top = Vec<(String, i64, u32)>;

/// What came and what went, by the rule of the page (`since` in `web/app.js`): words of files written by hand, those in
/// most files first. The number is the count now, or the last one before the word went.
struct News {
    word: String,
    files: u32,
    n: i64,
    gone: bool,
    /// One bit for each version.
    of: u32,
}
impl News {
    fn of(word: &str, files: u32, hits: &[(u32, i64)], versions: &[Version]) -> Option<News> {
        let (first, last) = (hits.first()?, hits.last()?);
        let now: i64 = hits.iter().map(|h| h.1).sum();
        let new = |step: u32| if now > 0 { first.0 > step } else { first.0 <= step && step < last.0 };
        let of = versions.iter().enumerate().filter(|(_, v)| new(v.step)).fold(0, |a, (k, _)| a | 1 << k);
        let short = || word.encode_utf16().count() <= 28;
        let n = if now > 0 { now } else { -last.1 };
        (of > 0 && files > 0 && short()).then(|| News { word: word.into(), files, n, gone: now <= 0, of })
    }
    fn since(all: &[News], version: usize, gone: bool) -> (Top, usize) {
        let mut mine: Vec<&News> = all.iter().filter(|x| x.gone == gone && x.of >> version & 1 == 1).collect();
        mine.sort_by_cached_key(|x| (std::cmp::Reverse((x.files, x.n)), key(&x.word)));
        (mine.iter().take(18).map(|x| (x.word.clone(), x.n, x.files)).collect(), mine.len())
    }
}

/// A word as the page has it.
struct One {
    key: Vec<u8>,
    /// What stands behind the key in a block.
    rest: Vec<u8>,
    news: Option<News>,
    peak: i64,
    /// It looks like a key or a password, so only its number is said.
    hidden: bool,
}
impl One {
    /// About so many bytes in a block: a neighbour has half of the key already.
    fn size(&self) -> usize {
        self.key.len() / 2 + self.rest.len() + 2
    }
}

/// Every word that was there `least` times at the same time: in how many files written by hand it stood (0: the page never
/// brings it up), how many times its number changed, and the changes as in [`pack::hits`]. In the order of the keys.
fn all_words(
    s: &Segment,
    files: Option<&Files>,
    people: &People,
    least: usize,
    versions: &[Version],
    p: &Progress,
) -> Result<Vec<One>, Error> {
    p.start("making the page", s.blocks().div_ceil(64));
    let mut all = story::all_lives(s, p, |e, hits| {
        let peak = Life::of(&hits).peak.1;
        if peak < least as i64 {
            return None;
        }
        let word = String::from_utf8_lossy(&e.word);
        if secret::is_secret(&word) || people.hidden.contains(word.as_ref()) {
            return Some(One { key: key(&word), rest: vec![], news: None, peak, hidden: true });
        }
        let n = files.map_or(1, |f| f.get(&e.word).copied().unwrap_or(0));
        let quiet = !story::is_name(&word) || people.parts.contains(word.as_ref());
        let mut rest = vec![];
        pack::number(&mut rest, if quiet { 0 } else { n as u64 });
        pack::number(&mut rest, hits.len() as u64);
        pack::hits(&mut rest, hits.iter().copied());
        rest.shrink_to_fit();
        let news = if quiet { None } else { News::of(&word, n, &hits, versions) };
        Some(One { key: key(&word), rest, news, peak, hidden: false })
    })?;
    all.sort_unstable_by(|a, b| a.key.cmp(&b.key));
    Ok(all)
}

/// The lowest height, from `from` on, with which all words that reached it need at most `room`, when `raw` bytes become
/// `size` bytes.
fn least_that_fits(all: &[One], from: usize, room: usize, raw: usize, size: usize) -> usize {
    let mut of: BTreeMap<i64, usize> = BTreeMap::new();
    all.iter().filter(|w| !w.hidden).for_each(|w| *of.entry(w.peak).or_default() += w.size());
    let mut sum = 0;
    let mut least = None;
    for (peak, n) in of.iter().rev() {
        sum += n;
        if sum as u128 * size as u128 > room as u128 * raw.max(1) as u128 {
            break;
        }
        least = Some(*peak as usize);
    }
    // When everything fits, the limit stays where it was. When nothing does, only the commonest words are left.
    let lowest = of.keys().next().map_or(1, |k| *k as usize);
    let common = of.keys().next_back().map_or(1, |k| *k as usize);
    match least {
        Some(k) if k <= from.max(lowest) => from,
        Some(k) => k,
        None => common.max(from),
    }
}

struct Squeezed {
    blocks: Vec<Block>,
    /// Bytes before it.
    raw: usize,
}
impl Squeezed {
    fn size(&self) -> usize {
        self.blocks.iter().map(|b| b.data.len()).sum()
    }
}
/// The words of at least this height in blocks. For each word: bytes shared with the key before, the rest of the key, and
/// [`One::rest`]. `every`: only one of so many blocks.
fn squeeze(all: &[One], min_peak: usize, block: usize, every: usize, p: &Progress) -> Result<Squeezed, Error> {
    let all: Vec<&One> = all.iter().filter(|w| !w.hidden && w.peak >= min_peak as i64).collect();
    let mut cuts = vec![0];
    let mut size = 0;
    for (k, w) in all.iter().enumerate() {
        size += w.size();
        if size > block {
            cuts.push(k + 1);
            size = 0;
        }
    }
    cuts.push(all.len());
    cuts.dedup();
    let blocks = cuts.len() - 1;
    p.start("squeezing the page", blocks.div_ceil(every));
    let found = each(p, blocks.div_ceil(every), |todo| {
        let mut out = vec![];
        while let Some(k) = todo.next() {
            let k = k * every;
            let mine = &all[cuts[k]..cuts[k + 1]];
            let mut raw = vec![];
            let mut last: &[u8] = &[];
            for One { key, rest, .. } in mine {
                let shared = last.iter().zip(key).take_while(|(a, b)| a == b).count();
                pack::number(&mut raw, shared as u64);
                pack::text(&mut raw, &key[shared..]);
                raw.extend_from_slice(rest);
                last = key;
            }
            let first = mine[0].key.clone();
            let sign = sign(cuts[k].checked_sub(1).map_or(&[], |n| &all[n].key), &first);
            let raw_size = mine.iter().map(|w| w.size()).sum::<usize>();
            out.push((k, raw_size, Block { first, sign, data: deflate(&raw) }));
        }
        Ok(out)
    })?;
    let mut found: Vec<_> = found.into_iter().flatten().collect();
    found.sort_unstable_by_key(|b| b.0);
    let raw = found.iter().map(|b| b.1).sum();
    Ok(Squeezed { blocks: found.into_iter().map(|b| b.2).collect(), raw })
}
/// The shortest beginning of `key` that comes behind `before` and does not end inside of a letter.
fn sign(before: &[u8], key: &[u8]) -> Vec<u8> {
    let same = before.iter().zip(key).take_while(|(a, b)| a == b).count();
    let end = (same + 1..key.len()).find(|&n| key[n] & 0xC0 != 0x80).unwrap_or(key.len());
    key[..end].to_vec()
}
impl Words {
    fn of(all: Vec<One>, blocks: Vec<Block>, min_peak: usize, versions: usize) -> Words {
        let (mut count, mut hidden, mut news) = (0, 0, vec![]);
        for w in all.into_iter().filter(|w| w.peak >= min_peak as i64) {
            if w.hidden {
                hidden += 1;
            } else {
                count += 1;
                news.extend(w.news);
            }
        }
        let since = (0..versions).map(|k| [false, true].map(|gone| News::since(&news, k, gone))).collect();
        Words { blocks, count, hidden, since }
    }
}

/// Each step: 5 bytes of its name, seconds since the step before, merge or not, title. The first gap counts from 1970.
/// Without `people` the titles are empty: they can name somebody in a form that no rule knows.
fn step_blocks(l: &List, dates: &[i64], people: Option<&People>, p: &Progress) -> Result<Vec<Vec<u8>>, Error> {
    let found = each(p, dates.len().div_ceil(STEPS), |todo| {
        let mut out = vec![];
        while let Some(k) = todo.next() {
            let mut raw = vec![];
            let mut before = 0;
            for (i, date) in dates.iter().enumerate().skip(k * STEPS).take(STEPS) {
                let s = l.step(i);
                raw.extend_from_slice(&s.id.0[..5]);
                pack::signed(&mut raw, date - before);
                raw.push(s.merge as u8);
                let title = people.map_or(String::new(), |p| p.cut(&secret::line(&s.title)));
                pack::text(&mut raw, title.as_bytes());
                before = *date;
            }
            out.push((k, deflate(&raw)));
        }
        Ok(out)
    })?;
    let mut all: Vec<_> = found.into_iter().flatten().collect();
    all.sort_unstable_by_key(|b| b.0);
    Ok(all.into_iter().map(|b| b.1).collect())
}

/// For letters that stand inside a page.
pub fn base64(b: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for x in b.chunks(3) {
        let v = (x[0] as u32) << 16 | (*x.get(1).unwrap_or(&0) as u32) << 8 | *x.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            out.push(if k <= x.len() { SIGNS[(v >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::sign;
    #[test]
    fn a_sign_stands_between_two_words() {
        for (before, key, want) in [
            ("", "abc\0abc", "a"),
            ("abc\0abc", "abd\0abd", "abd"),
            ("ab\0ab", "abc\0abc", "abc"),
            ("abc\0Abc", "abc\0abc", "abc\0a"),
            // Never half of a letter.
            ("e\0e", "\u{e9}\0\u{e9}", "\u{e9}"),
            ("\u{e8}\0\u{e8}", "\u{e9}\0\u{e9}", "\u{e9}"),
        ] {
            let s = sign(before.as_bytes(), key.as_bytes());
            assert_eq!(String::from_utf8_lossy(&s), want);
            assert!(before.as_bytes() < &s[..] && s[..] <= *key.as_bytes());
        }
    }
}
