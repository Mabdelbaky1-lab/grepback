//! The list on the disk: every word with all steps at which its number changed.
//!
//! One file covers a piece of the main line. New commits get a small new file; small files are joined from time to time.
//! From the start to the end of a file:
//!
//! | part | content |
//! |---|---|
//! | start | the 16 bytes [`MAGIC`] |
//! | hits | for each word: `gap * 4 + sign`, see [`crate::pack::hits`] |
//! | words | blocks of 64 words in the order of their bytes; each word: how many bytes it shares with the one before, the rest, the first step, the number at the end, the length of its hits |
//! | blocks | for each block: its first word, where its words and its hits lie, their two checksums |
//! | steps | object names, days, merge or not, titles |
//! | left | the files that were left out |
//! | table | where the parts lie, for which rules the list was made |
//! | end | length and checksum of the table, [`MAGIC`] again |
//!
//! Every byte is under a CRC-32 that is compared before the byte is used.

use crate::count::{heap, Counted, HEAPS};
use crate::pack::{self, Take};
use crate::skip::{in_order, Left, Skip, REASONS};
use crate::walk::Step;
use crate::{each, Error, Progress};
use grepback_git::check::crc32;
use grepback_git::pack::read_at;
use grepback_git::{Oid, OidKind};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MAGIC: &[u8; 16] = b"grepback list 1\n";
const BLOCK: usize = 64;

/// For which history and with which rules a list was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    pub kind: OidKind,
    pub skip: Skip,
    pub only: Vec<String>,
    pub not: Vec<String>,
    /// Older steps exist, but not on this computer.
    pub cut: bool,
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> Error + '_ {
    move |e| Error::Io(format!("{}: {e}", path.display()))
}
/// The only way in which this library makes a file. It fails when the name exists, also as a link to nowhere, so nothing
/// that somebody else has put there can be overwritten.
pub fn new_file(path: &Path) -> Result<File, Error> {
    std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(io(path))
}
fn broken<T>(path: &Path) -> Result<T, Error> {
    Err(Error::Damaged(format!("the list {} (delete it, it will be made again)", path.display())))
}

/// Writes one file. Words must come in the order of their bytes.
struct Writer<'p> {
    path: &'p Path,
    file: std::io::BufWriter<File>,
    /// Bytes of hits that are written.
    at: u64,
    words: u64,
    dict: Vec<u8>,
    blocks: Vec<u8>,
    // The open block.
    names: Vec<u8>,
    hits: Vec<u8>,
    in_block: usize,
    first: Vec<u8>,
    last: Vec<u8>,
}
impl<'p> Writer<'p> {
    fn new(path: &'p Path) -> Result<Self, Error> {
        let mut file = std::io::BufWriter::with_capacity(1 << 20, new_file(path)?);
        file.write_all(MAGIC).map_err(io(path))?;
        Ok(Writer {
            path,
            file,
            at: MAGIC.len() as u64,
            words: 0,
            dict: vec![],
            blocks: vec![],
            names: vec![],
            hits: vec![],
            in_block: 0,
            first: vec![],
            last: vec![],
        })
    }
    fn word(&mut self, w: &[u8], first: u32, now: i64, hits: &[u8]) -> Result<(), Error> {
        if self.in_block == BLOCK || self.hits.len() > 1 << 16 {
            self.close()?;
        }
        let shared = if self.in_block == 0 {
            self.first = w.to_vec();
            0
        } else {
            self.last.iter().zip(w).take_while(|(a, b)| a == b).count()
        };
        pack::number(&mut self.names, shared as u64);
        pack::text(&mut self.names, &w[shared..]);
        pack::number(&mut self.names, first as u64);
        pack::signed(&mut self.names, now);
        pack::number(&mut self.names, hits.len() as u64);
        self.hits.extend_from_slice(hits);
        self.last.clear();
        self.last.extend_from_slice(w);
        self.in_block += 1;
        self.words += 1;
        Ok(())
    }
    fn close(&mut self) -> Result<(), Error> {
        if self.in_block == 0 {
            return Ok(());
        }
        pack::text(&mut self.blocks, &self.first);
        pack::number(&mut self.blocks, self.in_block as u64);
        pack::number(&mut self.blocks, self.names.len() as u64);
        pack::number(&mut self.blocks, self.hits.len() as u64);
        self.blocks.extend_from_slice(&crc32(&self.names).to_le_bytes());
        self.blocks.extend_from_slice(&crc32(&self.hits).to_le_bytes());
        self.file.write_all(&self.hits).map_err(io(self.path))?;
        self.at += self.hits.len() as u64;
        self.dict.append(&mut self.names);
        self.hits.clear();
        self.in_block = 0;
        Ok(())
    }
    fn finish(mut self, about: &About, steps: &[Step], left: &[Left]) -> Result<(), Error> {
        self.close()?;
        let h = about.kind.bytes();
        let mut s = vec![];
        steps.iter().for_each(|x| s.extend_from_slice(&x.id.0[..h]));
        steps.iter().for_each(|x| s.extend_from_slice(&x.date.to_le_bytes()));
        steps.iter().for_each(|x| s.push(x.merge as u8));
        let mut end = 0u32;
        for x in steps {
            end = end.saturating_add(title(x).len() as u32);
            s.extend_from_slice(&end.to_le_bytes());
        }
        steps.iter().for_each(|x| s.extend_from_slice(title(x).as_bytes()));

        let mut l = vec![];
        pack::number(&mut l, left.len() as u64);
        for x in left {
            pack::text(&mut l, x.path.as_bytes());
            l.push(x.reason as u8);
            pack::number(&mut l, x.hits.len() as u64);
            pack::hits(&mut l, x.hits.iter().map(|h| (h.0, h.1 as i64)));
        }

        let mut t = vec![h as u8, about.skip.0, about.cut as u8];
        pack::number(&mut t, about.only.len() as u64);
        about.only.iter().for_each(|o| pack::text(&mut t, o.as_bytes()));
        pack::number(&mut t, steps.len() as u64);
        pack::number(&mut t, self.words);
        for part in [&self.dict, &self.blocks, &s, &l] {
            pack::number(&mut t, self.at);
            pack::number(&mut t, part.len() as u64);
            t.extend_from_slice(&crc32(part).to_le_bytes());
            self.file.write_all(part).map_err(io(self.path))?;
            self.at += part.len() as u64;
        }
        // At the end, so that a list from before there was `--not` is still right.
        pack::number(&mut t, about.not.len() as u64);
        about.not.iter().for_each(|o| pack::text(&mut t, o.as_bytes()));
        let sum = crc32(&t);
        self.file.write_all(&t).map_err(io(self.path))?;
        let mut last = vec![];
        last.extend_from_slice(&(t.len() as u32).to_le_bytes());
        last.extend_from_slice(&sum.to_le_bytes());
        last.extend_from_slice(MAGIC);
        self.file.write_all(&last).map_err(io(self.path))?;
        self.file.flush().map_err(io(self.path))
    }
}
/// Titles are shown in one line. A longer one is no title.
fn title(s: &Step) -> &str {
    let mut end = s.title.len().min(300);
    while !s.title.is_char_boundary(end) {
        end -= 1;
    }
    &s.title[..end]
}

/// The words of one heap, put together from all threads, in the order of their bytes.
#[derive(Default)]
struct Heap {
    /// End of the text, first step, number at the end, end of the hits.
    words: Vec<(u32, u32, i64, u64)>,
    text: Vec<u8>,
    hits: Vec<u8>,
}
impl Heap {
    fn word(&self, k: usize) -> &[u8] {
        let from = if k == 0 { 0 } else { self.words[k - 1].0 };
        &self.text[from as usize..self.words[k].0 as usize]
    }
    fn hits(&self, k: usize) -> &[u8] {
        let from = if k == 0 { 0 } else { self.words[k - 1].3 };
        &self.hits[from as usize..self.words[k].3 as usize]
    }
}

/// Puts the finds of all threads together and writes the list.
pub fn write(path: &Path, counted: &Counted, steps: &[Step], about: &About, p: &Progress) -> Result<(), Error> {
    // Which words of each thread belong to which heap.
    p.start("sorting the words", counted.parts.len() + HEAPS);
    let members = each(p, counted.parts.len(), |todo| {
        let mut out = vec![];
        while let Some(k) = todo.next() {
            let words = &counted.parts[k].words;
            let mut heaps: Vec<Vec<u32>> = vec![vec![]; HEAPS];
            for n in 0..words.len() as u32 {
                heaps[heap(words.get(n))].push(n);
            }
            out.push((k, heaps));
        }
        Ok(out)
    })?;
    let mut by_part: Vec<Vec<Vec<u32>>> = vec![vec![]; counted.parts.len()];
    members.into_iter().flatten().for_each(|(k, heaps)| by_part[k] = heaps);
    let done = each(p, HEAPS, |todo| {
        let mut out = vec![];
        while let Some(k) = todo.next() {
            out.push(together(counted, &by_part, k)?);
        }
        Ok(out)
    })?;
    let heaps: Vec<Heap> = done.into_iter().flatten().collect();

    let mut w = Writer::new(path)?;
    let mut next: BinaryHeap<_> =
        heaps.iter().enumerate().filter(|h| !h.1.words.is_empty()).map(|(h, x)| Reverse((x.word(0), h, 0))).collect();
    while let Some(Reverse((word, h, k))) = next.pop() {
        let (_, first, now, _) = heaps[h].words[k];
        w.word(word, first, now, heaps[h].hits(k))?;
        if k + 1 < heaps[h].words.len() {
            next.push(Reverse((heaps[h].word(k + 1), h, k + 1)));
        }
    }
    w.finish(about, steps, &counted.left)
}

fn together(counted: &Counted, members: &[Vec<Vec<u32>>], heap: usize) -> Result<Heap, Error> {
    let mut list: Vec<(&[u8], u32, u32)> = vec![];
    for (part, x) in counted.parts.iter().enumerate() {
        list.extend(members[part][heap].iter().map(|&n| (x.words.get(n), part as u32, n)));
    }
    // The first eight bytes decide nearly always, and comparing one number is quick.
    list.sort_unstable_by(|a, b| head(a.0).cmp(&head(b.0)).then_with(|| a.0.cmp(b.0)));
    // A common number for each word, found by the number that its thread gave.
    let mut numbers: Vec<Vec<u32>> = members.iter().map(|m| vec![0; m[heap].len()]).collect();
    let mut names: Vec<&[u8]> = vec![];
    for &(w, part, n) in &list {
        if names.last() != Some(&w) {
            names.push(w);
        }
        let at = members[part as usize][heap].partition_point(|&m| m < n);
        numbers[part as usize][at] = names.len() as u32 - 1;
    }
    drop(list);
    // First count, then fill: all hits of a word side by side.
    let read = |give: &mut dyn FnMut(usize, u32, i64)| -> Result<(), Error> {
        for (part, x) in counted.parts.iter().enumerate() {
            let mut t = Take::new(&x.heaps[heap]);
            let mut word = 0i64;
            while !t.is_empty() {
                word += t.signed();
                let at = members[part][heap].partition_point(|&m| (m as i64) < word);
                let number = numbers[part][at] as usize;
                let mut before = 0;
                for _ in 0..t.number() {
                    let (step, n) = t.hit(&mut before);
                    give(number, step, n);
                }
                t.done("while it was made")?;
            }
        }
        Ok(())
    };
    let mut ends = vec![0usize; names.len() + 1];
    read(&mut |w, _, _| ends[w + 1] += 1)?;
    for k in 1..ends.len() {
        ends[k] += ends[k - 1];
    }
    let mut free = ends.clone();
    let mut all = vec![(0u32, 0i64); ends[names.len()]];
    read(&mut |w, step, n| {
        all[free[w]] = (step, n);
        free[w] += 1;
    })?;
    let mut out = Heap::default();
    for (k, w) in names.iter().enumerate() {
        let mine = &mut all[ends[k]..ends[k + 1]];
        mine.sort_unstable_by_key(|h| h.0);
        let mut sums: Vec<(u32, i64)> = Vec::with_capacity(mine.len());
        for &(step, n) in mine.iter() {
            match sums.last_mut() {
                Some(l) if l.0 == step => l.1 += n,
                _ => sums.push((step, n)),
            }
        }
        sums.retain(|h| h.1 != 0);
        let Some(&(first, _)) = sums.first() else { continue };
        pack::hits(&mut out.hits, sums.iter().copied());
        out.text.extend_from_slice(w);
        out.words.push((out.text.len() as u32, first, sums.iter().map(|h| h.1).sum(), out.hits.len() as u64));
    }
    Ok(out)
}
fn head(w: &[u8]) -> u64 {
    let mut b = [0; 8];
    let n = w.len().min(8);
    b[..n].copy_from_slice(&w[..n]);
    u64::from_be_bytes(b)
}

struct Block {
    first: Vec<u8>,
    count: usize,
    names: (u64, usize, u32),
    hits: (u64, usize, u32),
}

/// One word of the list.
#[derive(Clone, Debug)]
pub struct Entry {
    pub word: Vec<u8>,
    /// The first step at which it was there. Counted from the start of this file.
    pub first: u32,
    /// How much its number grew in this file.
    pub now: i64,
    /// Where its hits lie in the hits of the block.
    hits: std::ops::Range<usize>,
}

/// A word with the steps at which its number changed.
pub type Found = (Entry, Vec<(u32, i64)>);

/// One file of the list, open for questions.
pub struct Segment {
    pub path: PathBuf,
    file: File,
    pub about: About,
    pub words: u64,
    pub left: Vec<Left>,
    /// Bytes on the disk.
    pub size: u64,
    count: usize,
    steps: Vec<u8>,
    blocks: Vec<Block>,
}
impl Segment {
    pub fn open(path: &Path) -> Result<Segment, Error> {
        let file = File::open(path).map_err(io(path))?;
        let size = file.metadata().map_err(io(path))?.len();
        let read = |at: u64, n: usize| -> Result<Vec<u8>, Error> {
            if at.saturating_add(n as u64) > size {
                return broken(path);
            }
            let mut b = vec![0; n];
            read_at(&file, at, &mut b).map_err(io(path))?;
            Ok(b)
        };
        if size < 56 {
            return broken(path);
        }
        let end = read(size - 24, 24)?;
        let le = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let n = le(&end) as u64;
        if &end[8..] != MAGIC || n + 24 + 16 > size || read(0, 16)? != MAGIC {
            return broken(path);
        }
        let table = read(size - 24 - n, n as usize)?;
        if crc32(&table) != le(&end[4..]) {
            return broken(path);
        }
        let mut t = Take::new(&table);
        let head = t.bytes(3);
        let &[h, skip, cut] = head else { return broken(path) };
        let kind = if h == 20 { OidKind::Sha1 } else { OidKind::Sha256 };
        let only = (0..t.number().min(10_000)).map(|_| t.string()).collect();
        let (count, words) = (t.number() as usize, t.number());
        let mut parts = vec![];
        for _ in 0..4 {
            let (at, len) = (t.number(), t.number() as usize);
            let sum = t.bytes(4);
            t.done("table")?;
            parts.push((at, len, le(sum)));
        }
        let not = if t.is_empty() { 0 } else { t.number().min(10_000) };
        let not = (0..not).map(|_| t.string()).collect();
        t.done("table")?;
        let part = |k: usize| -> Result<Vec<u8>, Error> {
            let b = read(parts[k].0, parts[k].1)?;
            if crc32(&b) == parts[k].2 {
                Ok(b)
            } else {
                broken(path)
            }
        };
        let raw = part(1)?;
        let mut t = Take::new(&raw);
        let mut blocks = vec![];
        let (mut names, mut hits) = (parts[0].0, 16u64);
        while !t.is_empty() {
            let first = t.text().to_vec();
            let count = t.number() as usize;
            let (a, b) = (t.number() as usize, t.number() as usize);
            let sums = t.bytes(8);
            t.done("blocks")?;
            blocks.push(Block { first, count, names: (names, a, le(sums)), hits: (hits, b, le(&sums[4..])) });
            names += a as u64;
            hits += b as u64;
        }
        let steps = part(2)?;
        if (count as u64) * (kind.bytes() as u64 + 13) > steps.len() as u64 {
            return broken(path);
        }
        let raw = part(3)?;
        let mut t = Take::new(&raw);
        let mut left = vec![];
        for _ in 0..t.number() {
            let path = t.string();
            let reason = REASONS[(t.bytes(1).first().copied().unwrap_or(0) as usize).min(REASONS.len() - 1)];
            let mut before = 0;
            let small = |h: (u32, i64)| (h.0, h.1.clamp(i32::MIN as i64, i32::MAX as i64) as i32);
            let hits = (0..t.number()).map_while(|_| (!t.is_empty()).then(|| small(t.hit(&mut before)))).collect();
            t.done("files that were left out")?;
            left.push(Left { path, reason, hits });
        }
        let about = About { kind, skip: Skip(skip), only, not, cut: cut == 1 };
        Ok(Segment { path: path.to_path_buf(), file, about, words, left, size, count, steps, blocks })
    }
    pub fn steps(&self) -> usize {
        self.count
    }
    /// The files that were left out, as they were after so many steps.
    pub fn left_until(&self, keep: usize) -> impl Iterator<Item = Left> + '_ {
        self.left.iter().filter_map(move |l| {
            let hits: Vec<_> = l.hits.iter().copied().filter(|h| (h.0 as usize) < keep).collect();
            (!hits.is_empty()).then(|| Left { hits, ..l.clone() })
        })
    }
    pub fn id(&self, k: usize) -> Oid {
        let h = self.about.kind.bytes();
        Oid::new(&self.steps[k * h..(k + 1) * h])
    }
    pub fn date(&self, k: usize) -> i64 {
        let at = self.count * self.about.kind.bytes() + 8 * k;
        i64::from_le_bytes(self.steps[at..at + 8].try_into().unwrap_or([0; 8]))
    }
    pub fn step(&self, k: usize) -> Step {
        let at = self.count * (self.about.kind.bytes() + 8);
        let ends = at + self.count;
        let texts = ends + 4 * self.count;
        let end = |k: usize| {
            let b = &self.steps[ends + 4 * k..ends + 4 * k + 4];
            u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize
        };
        let from = if k == 0 { 0 } else { end(k - 1) };
        let title = self.steps.get(texts + from..texts + end(k)).unwrap_or(&[]);
        Step {
            id: self.id(k),
            date: self.date(k),
            merge: self.steps[at + k] == 1,
            title: String::from_utf8_lossy(title).into_owned(),
        }
    }
    fn part(&self, (at, len, sum): (u64, usize, u32)) -> Result<Vec<u8>, Error> {
        if at.saturating_add(len as u64) > self.size {
            return broken(&self.path);
        }
        let mut b = vec![0; len];
        read_at(&self.file, at, &mut b).map_err(io(&self.path))?;
        if crc32(&b) == sum {
            Ok(b)
        } else {
            broken(&self.path)
        }
    }
    pub fn blocks(&self) -> usize {
        self.blocks.len()
    }
    /// The words of one block, in order.
    pub fn names(&self, block: usize) -> Result<Vec<Entry>, Error> {
        let b = &self.blocks[block];
        let raw = self.part(b.names)?;
        let mut t = Take::new(&raw);
        let mut out: Vec<Entry> = Vec::with_capacity(b.count.min(BLOCK));
        let mut at = 0;
        for _ in 0..b.count {
            let shared = t.number() as usize;
            let rest = t.text();
            let mut word = Vec::with_capacity(shared.min(200) + rest.len());
            match out.last() {
                Some(l) if shared <= l.word.len() => word.extend_from_slice(&l.word[..shared]),
                None if shared == 0 => {}
                _ => return broken(&self.path),
            }
            word.extend_from_slice(rest);
            let (first, now, len) = (t.small(), t.signed(), t.number() as usize);
            t.done("words")?;
            out.push(Entry { word, first, now, hits: at..at.saturating_add(len) });
            at = at.saturating_add(len);
        }
        if at != b.hits.1 {
            return broken(&self.path);
        }
        Ok(out)
    }
    /// All hits of a block. The hits of its words are found in it with [`Segment::hits_of`].
    pub fn hits(&self, block: usize) -> Result<Vec<u8>, Error> {
        self.part(self.blocks[block].hits)
    }
    /// The steps at which the number of a word changed, counted from the start of this file.
    pub fn hits_of(&self, all: &[u8], e: &Entry) -> Result<Vec<(u32, i64)>, Error> {
        let mut t = Take::new(all.get(e.hits.clone()).unwrap_or(&[]));
        let mut out = vec![];
        let mut before = 0;
        while !t.is_empty() {
            let h = t.hit(&mut before);
            if h.0 as usize >= self.count {
                return broken(&self.path);
            }
            out.push(h);
        }
        t.done("hits")?;
        Ok(out)
    }
    /// The blocks that can hold words from `from` on.
    pub fn block_of(&self, word: &[u8]) -> usize {
        self.blocks.partition_point(|b| b.first.as_slice() <= word).saturating_sub(1)
    }
    pub fn first_of(&self, block: usize) -> &[u8] {
        &self.blocks[block].first
    }
    pub fn find(&self, word: &[u8]) -> Result<Option<Found>, Error> {
        if self.blocks.is_empty() {
            return Ok(None);
        }
        let block = self.block_of(word);
        let names = self.names(block)?;
        let Ok(k) = names.binary_search_by(|e| e.word.as_slice().cmp(word)) else { return Ok(None) };
        let hits = self.hits_of(&self.hits(block)?, &names[k])?;
        Ok(Some((names[k].clone(), hits)))
    }
}

/// Joins neighbouring pieces of the main line. Of each piece only the first `keep` steps are taken.
pub fn join(path: &Path, pieces: &[(&Segment, usize)]) -> Result<(), Error> {
    struct Reader<'a> {
        s: &'a Segment,
        base: u32,
        keep: u32,
        block: usize,
        names: std::vec::IntoIter<Entry>,
        hits: Vec<u8>,
        now: Option<Entry>,
    }
    impl Reader<'_> {
        fn next(&mut self) -> Result<(), Error> {
            self.now = self.names.next();
            if self.now.is_none() && self.block < self.s.blocks() {
                self.names = self.s.names(self.block)?.into_iter();
                self.hits = self.s.hits(self.block)?;
                self.block += 1;
                self.now = self.names.next();
            }
            Ok(())
        }
    }
    let mut readers = vec![];
    let mut base = 0;
    let mut steps = vec![];
    let mut left = vec![];
    for &(s, keep) in pieces {
        let mut r = Reader { s, base, keep: keep as u32, block: 0, names: vec![].into_iter(), hits: vec![], now: None };
        r.next()?;
        readers.push(r);
        steps.extend((0..keep).map(|k| s.step(k)));
        left.extend(s.left_until(keep).map(|mut l| {
            l.hits.iter_mut().for_each(|h| h.0 += base);
            l
        }));
        base += keep as u32;
    }
    let mut w = Writer::new(path)?;
    let mut bytes = vec![];
    while let Some(word) = readers.iter().filter_map(|r| r.now.as_ref().map(|e| &e.word)).min().cloned() {
        let mut all: Vec<(u32, i64)> = vec![];
        for r in &mut readers {
            if let Some(e) = r.now.as_ref().filter(|e| e.word == word) {
                let hits = r.s.hits_of(&r.hits, e)?;
                all.extend(hits.into_iter().filter(|h| h.0 < r.keep).map(|(step, n)| (step + r.base, n)));
                r.next()?;
            }
        }
        let Some(&(first, _)) = all.first() else { continue };
        bytes.clear();
        pack::hits(&mut bytes, all.iter().copied());
        w.word(&word, first, all.iter().map(|h| h.1).sum(), &bytes)?;
    }
    let about = About { cut: pieces.first().is_some_and(|x| x.0.about.cut), ..pieces[0].0.about.clone() };
    w.finish(&about, &steps, &in_order(left))
}
