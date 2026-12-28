//! The whole history in one small file that a page can read without a server.
//!
//! ```text
//! 16 bytes   "grepback page 2\n"
//! 4 bytes    length of the head, lowest byte first
//! head       JSON: name, rules, where the blocks lie
//! blocks     each one squeezed by itself (RFC 1951, "deflate-raw" in browsers)
//! ```
//!
//! A page that is one file holds everything; a page on the web can ask only for the blocks it needs (`Range`).
//! The numbers are those of the list, change by change. The names of the authors, addresses and things that look like a
//! key do not get into this file.

use crate::ask::Life;
use crate::deflate::deflate;
use crate::index::{join, Segment};
use crate::json::Json;
use crate::list::List;
use crate::people::People;
use crate::story::{self, Tale, Tales};
use crate::{day, each, pack, secret, words, Error, Progress};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const MAGIC: &[u8; 16] = b"grepback page 2\n";
pub const FORM: i64 = 2;
/// Bytes of a block before it is squeezed.
const BLOCK: usize = 48 << 10;
const STEPS: usize = 256;
/// A password stands in few places at once. What stands there more often is a word like `sha256`.
const RARE: i64 = 5;

#[derive(Clone, Debug)]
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
}

/// The order of words in the file: upper and lower case side by side.
pub fn key(w: &str) -> Vec<u8> {
    let mut k: String = w.chars().flat_map(char::to_lowercase).collect();
    k.push('\0');
    k += w;
    k.into_bytes()
}

/// The page in parts, for the web: names and contents of the files `head.json` and `NAME.bin`. A name is one letter
/// (`s` steps, `w` words, `l` last lines) and the first 16 digits of the SHA-256 of the content. The head is that of
/// form 2 with `"parts":true`; `samples/parts` shows one, `tools/parts.py` reads, makes and compares them.
pub fn make_parts(_l: &List, _o: &Options, _p: &Progress) -> Result<Vec<(String, Vec<u8>)>, Error> {
    crate::not_yet("a page in parts")
}

pub fn make(l: &List, o: &Options, p: &Progress) -> Result<Vec<u8>, Error> {
    if o.public {
        return crate::not_yet("--public");
    }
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
        (0..23).map(|k| tags[tags.len() * k / 23].0).collect()
    };
    looks.push(last);
    looks.sort_unstable();
    looks.dedup();
    p.start("reading the files", 1);
    let files = story::files_of(l, &looks, &mut people)?;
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
    let t = match &files {
        Some(f) => story::tales(l, s, f, &people, p)?,
        None => Tales::default(),
    };
    // What looks like a password starts no page, whoever asked for it.
    let fine = |w: &String| !secret::is_secret(w) && !people.hidden.contains(w);
    let start: Vec<String> = if o.start.iter().any(fine) {
        o.start.iter().filter(|w| fine(w)).cloned().collect()
    } else {
        vec![match t.start {
            Some(w) => w,
            None => most_used(s, files.as_ref(), &people, p)?,
        }]
    };
    let known = |t: &&Tale| t.words.iter().all(|w| fine(w) && s.find(w.as_bytes()).is_ok_and(|x| x.is_some()));
    let tales: Vec<&Tale> = if o.tales.is_empty() { &t.tales } else { &o.tales }.iter().filter(known).collect();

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

    let mut more = Json::default();
    more.object(|j| {
        j.key("still").object(|j| {
            for (w, (n, _, path)) in &still {
                j.key(&String::from_utf8_lossy(w)).list(|j| {
                    // 0: it stands there, but not all of these files could be read, so there is no number.
                    j.number(if whole { *n } else { 0 }).text(&secret::plain(path));
                });
            }
        });
        j.key("last").object(|j| {
            for x in &t.last {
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
    let more = deflate(more.out.as_bytes());

    let mut min_peak = 1;
    loop {
        let (blocks, words, hidden) = word_blocks(s, files.as_ref(), &people, min_peak, p)?;
        let steps = step_blocks(l, &dates, &people, p)?;
        let size = blocks.iter().map(|b| b.1.len()).sum::<usize>() + steps.iter().map(Vec::len).sum::<usize>();
        if size > o.most && min_peak < 1 << 20 {
            // Half as many words need roughly half the room.
            min_peak = (min_peak + 1).max(min_peak * size / o.most * 3 / 4);
            continue;
        }
        let mut j = Json::default();
        j.object(|j| {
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
            j.key("from").text(&day::text(dates[0])).key("to").text(&day::text(dates[dates.len() - 1]));
            j.key("history_complete").yes(!l.cut());
            // Things that the page must say, because its numbers do not show them.
            j.key("uncounted_read").yes(whole).key("future").number(l.from_the_future() as i64);
            j.key("replaced").yes(l.repo.replaced > 0 || l.repo.grafts);
            j.key("only").list(|j| {
                l.only.iter().for_each(|x| {
                    j.text(&secret::plain(x));
                })
            });
            j.key("words").number(words as i64);
            // Words that were never there so often at the same time are not in this file.
            j.key("min_peak").number(min_peak as i64).key("hidden_keys").number(hidden as i64);
            j.key("start").list(|j| {
                start.iter().take(3).for_each(|w| {
                    j.text(&secret::word(w));
                })
            });
            j.key("tales").list(|j| {
                for t in &tales {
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
                for (step, name) in &tags {
                    j.list(|j| {
                        j.number(*step as i64).text(name);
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
            let mut at = 0;
            j.key("word_blocks").list(|j| {
                for (first, b) in &blocks {
                    j.list(|j| {
                        j.text(&String::from_utf8_lossy(first)).number(at as i64).number(b.len() as i64);
                    });
                    at += b.len();
                }
            });
            j.key("steps_per_block").number(STEPS as i64);
            j.key("step_blocks").list(|j| {
                for b in &steps {
                    j.list(|j| {
                        j.number(at as i64).number(b.len() as i64);
                    });
                    at += b.len();
                }
            });
            j.key("last_block").list(|j| {
                j.number(at as i64).number(more.len() as i64);
            });
        });
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&(j.out.len() as u32).to_le_bytes());
        out.extend_from_slice(j.out.as_bytes());
        blocks.iter().for_each(|b| out.extend_from_slice(&b.1));
        steps.iter().for_each(|b| out.extend_from_slice(b));
        out.extend_from_slice(&more);
        return Ok(out);
    }
}

type Files = HashMap<Vec<u8>, u32>;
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

type Blocks = Vec<(Vec<u8>, Vec<u8>)>;

/// Each word: bytes shared with the key before, the rest of the key, in how many files written by hand it stood
/// (0: the page never brings it up), how many times its number changed, and the changes as in [`pack::hits`].
fn word_blocks(
    s: &Segment,
    files: Option<&Files>,
    people: &People,
    min_peak: usize,
    p: &Progress,
) -> Result<(Blocks, usize, usize), Error> {
    p.start("making the page", s.blocks().div_ceil(64));
    let found = story::all_lives(s, p, |e, hits| {
        if min_peak > 1 && Life::of(&hits).peak.1 < min_peak as i64 {
            return None;
        }
        let word = String::from_utf8_lossy(&e.word);
        if secret::is_secret(&word) || people.hidden.contains(word.as_ref()) {
            return Some(None);
        }
        let n = files.map_or(1, |f| f.get(&e.word).copied().unwrap_or(0));
        let quiet = !story::is_name(&word) || people.parts.contains(word.as_ref());
        let mut rest = vec![];
        pack::number(&mut rest, if quiet { 0 } else { n as u64 });
        pack::number(&mut rest, hits.len() as u64);
        pack::hits(&mut rest, hits.iter().copied());
        Some(Some((key(&word), rest)))
    })?;
    let mut all: Vec<(Vec<u8>, Vec<u8>)> = Vec::with_capacity(found.len());
    let mut hidden = 0;
    for x in found {
        match x {
            Some(x) => all.push(x),
            None => hidden += 1,
        }
    }
    all.sort_unstable();
    let words = all.len();
    let mut cuts = vec![0];
    let mut size = 0;
    for (k, (a, b)) in all.iter().enumerate() {
        size += a.len() / 2 + b.len() + 2;
        if size > BLOCK {
            cuts.push(k + 1);
            size = 0;
        }
    }
    cuts.push(words);
    cuts.dedup();
    p.start("squeezing the page", cuts.len() - 1);
    let mut blocks = each(p, cuts.len() - 1, |todo| {
        let mut out = vec![];
        while let Some(k) = todo.next() {
            let mut raw = vec![];
            let mut last: &[u8] = &[];
            for (key, rest) in &all[cuts[k]..cuts[k + 1]] {
                let shared = last.iter().zip(key).take_while(|(a, b)| a == b).count();
                pack::number(&mut raw, shared as u64);
                pack::text(&mut raw, &key[shared..]);
                raw.extend_from_slice(rest);
                last = key;
            }
            out.push((k, (all[cuts[k]].0.clone(), deflate(&raw))));
        }
        Ok(out)
    })?;
    let mut blocks: Vec<_> = blocks.iter_mut().flat_map(std::mem::take).collect();
    blocks.sort_unstable_by_key(|b| b.0);
    Ok((blocks.into_iter().map(|b| b.1).collect(), words, hidden))
}

/// Each step: 5 bytes of its name, seconds since the step before, merge or not, title. The first gap counts from 1970.
fn step_blocks(l: &List, dates: &[i64], people: &People, p: &Progress) -> Result<Vec<Vec<u8>>, Error> {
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
                pack::text(&mut raw, people.cut(&secret::line(&s.title)).as_bytes());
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
