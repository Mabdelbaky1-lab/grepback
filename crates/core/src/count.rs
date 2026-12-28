//! The second half of the work, and the trick.
//!
//! A pack stores most versions of a file as a difference to another version: "copy these bytes, insert those".
//! So the words of a version are the words of its base, minus the words where nothing was copied, plus the words where
//! something was inserted:
//!
//! ```text
//! words(version) = words(base) + D(version)            D is a short list like { oldName: -1, newName: +1 }
//! ```
//!
//! Now follow that through a whole family of versions (a base, everything stored as a difference to it, everything stored
//! as a difference to that ...). How often is a word in the project at step `t`? It is the sum over all versions `v` that
//! are there at step `t`. Put the first line in, collect the terms, and each `D` stands there once, multiplied with
//! *the number of versions present at step t that descend from it*. When a file goes from one version to the next one of
//! the same family, that number does not change, so for almost all differences there is nothing to do at all.
//!
//! Every stored difference is read once. Two versions are compared only where a chain of differences ends and git
//! stored the next version whole: see [`chain_families`].

use crate::same::Lines;
use crate::skip::{in_order, Left, Reason, Skip, HEAD, LARGE};
use crate::walk::{Event, Walked};
use crate::{each, pack, words, Error, Progress};
use grepback_git::delta;
use grepback_git::store::Reader;
use grepback_git::{Place, Store};
use std::collections::{HashMap, HashSet};

/// The number of a word went up or down by `n` with this step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub word: u32,
    pub step: u32,
    /// A word can stand a million times in one text, and that text in a thousand files.
    pub n: i64,
}

/// The words of one thread with their numbers.
#[derive(Default)]
pub struct Words {
    /// Hash and number + 1. 0: free.
    table: Vec<(u32, u32)>,
    ends: Vec<u32>,
    text: Vec<u8>,
}
impl Words {
    pub fn len(&self) -> usize {
        self.ends.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }
    pub fn get(&self, n: u32) -> &[u8] {
        let from = if n == 0 { 0 } else { self.ends[n as usize - 1] };
        &self.text[from as usize..self.ends[n as usize] as usize]
    }
    #[inline]
    pub(crate) fn number(&mut self, w: &[u8]) -> u32 {
        if self.ends.len() * 2 >= self.table.len() {
            self.grow();
        }
        let h = hash(w);
        let mask = self.table.len() - 1;
        let mut i = h as usize & mask;
        loop {
            let (g, n) = self.table[i];
            if n == 0 {
                break;
            }
            if g == h && self.get(n - 1) == w {
                return n - 1;
            }
            i = (i + 1) & mask;
        }
        self.text.extend_from_slice(w);
        self.ends.push(self.text.len() as u32);
        self.table[i] = (h, self.ends.len() as u32);
        self.ends.len() as u32 - 1
    }
    #[cold]
    fn grow(&mut self) {
        let size = (self.table.len() * 2).max(1 << 12);
        let old = std::mem::replace(&mut self.table, vec![(0, 0); size]);
        for x in old.into_iter().filter(|x| x.1 > 0) {
            let mut i = x.0 as usize & (size - 1);
            while self.table[i].1 > 0 {
                i = (i + 1) & (size - 1);
            }
            self.table[i] = x;
        }
    }
}
#[inline]
fn hash(w: &[u8]) -> u32 {
    const K: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut h = w.len() as u64;
    let mut parts = w.chunks_exact(8);
    for p in &mut parts {
        let x = u64::from_le_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
        h = (h ^ x).wrapping_mul(K);
        h ^= h >> 29;
    }
    let mut x = 0;
    for &b in parts.remainder() {
        x = x << 8 | b as u64;
    }
    h = (h ^ x).wrapping_mul(K);
    (h ^ h >> 32) as u32
}

/// What one thread found.
pub struct Part {
    pub words: Words,
    /// The hits, in heaps by the hash of the word, so that all threads can help to put them together.
    /// A run of numbers for each word: gap to the word before, how many hits, the hits. See [`crate::pack`].
    pub heaps: Vec<Vec<u8>>,
    /// The last word that was written to each heap.
    last: Vec<u32>,
    /// A heap with more bytes than that is put in order.
    full: Vec<usize>,
    /// The first of these limits.
    least: usize,
    left: Vec<(u32, Reason)>,
    /// Hits of the one piece of text that was asked for.
    needle: Vec<(u32, i64)>,
    pub secrets: HashSet<Vec<u8>>,
    pub work: Work,
}
impl Counted {
    /// The answer to a task with a needle: the steps at which its number changed.
    pub fn needle(&self) -> Vec<(u32, i64)> {
        let mut all: Vec<(u32, i64)> = self.parts.iter().flat_map(|p| p.needle.iter().copied()).collect();
        all.sort_unstable();
        all.dedup_by(|b, a| {
            let same = a.0 == b.0;
            if same {
                a.1 += b.1;
            }
            same
        });
        all.retain(|h| h.1 != 0);
        all
    }
}
impl Default for Part {
    fn default() -> Self {
        Part {
            words: Words::default(),
            heaps: vec![vec![]; HEAPS],
            last: vec![0; HEAPS],
            full: vec![FULL / HEAPS; HEAPS],
            least: FULL / HEAPS,
            left: vec![],
            needle: vec![],
            secrets: HashSet::new(),
            work: Work::default(),
        }
    }
}
impl Part {
    /// Brings the hits of each word in a heap together, which came one by one from many files. Then every step is a small
    /// gap, and what files gave to each other is gone. It is worth the time only for large histories, whose heaps would not
    /// fit into the memory.
    fn tidy(&mut self, k: usize, [hits, spare]: &mut [Vec<Hit>; 2]) {
        hits.clear();
        let mut t = pack::Take::new(&self.heaps[k]);
        let mut word = 0;
        while !t.is_empty() {
            word += t.signed();
            let mut before = 0;
            for _ in 0..t.number() {
                let (step, n) = t.hit(&mut before);
                hits.push(Hit { word: word as u32, step, n });
            }
        }
        sort(hits, spare);
        self.heaps[k].clear();
        self.last[k] = 0;
        for of_word in hits.chunk_by(|a, b| a.word == b.word) {
            self.add(k, of_word);
        }
        self.full[k] = self.least.max(2 * self.heaps[k].len());
        self.heaps[k].shrink_to(self.full[k]);
    }
    /// Writes the hits of one word, in the order of their steps, behind the others of its heap.
    fn add(&mut self, k: usize, of_word: &[Hit]) {
        let to = &mut self.heaps[k];
        pack::signed(to, of_word[0].word as i64 - self.last[k] as i64);
        self.last[k] = of_word[0].word;
        pack::number(to, of_word.len() as u64);
        pack::hits(to, of_word.iter().map(|h| (h.step, h.n)));
    }
}
pub const HEAPS: usize = 64;
/// The heap of a word. The same in all threads.
pub fn heap(w: &[u8]) -> usize {
    (hash(w) >> 26) as usize
}

/// How much was read, for people who want to know whether the trick is worth something.
#[derive(Default, Clone, Copy, Debug)]
pub struct Work {
    pub versions: u64,
    /// So many of them git has stored whole.
    pub whole: u64,
    /// Bytes of all versions.
    pub text: u64,
    /// Bytes that were unpacked: whole versions and differences.
    pub unpacked: u64,
    /// Words that were looked at.
    pub words: u64,
}

/// How the words are counted. The second way is there to check the first one and to measure against it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// Through the stored differences.
    Differences,
    /// Each different version of each file once, all its words.
    EachVersion,
}

pub struct Counted {
    pub parts: Vec<Part>,
    pub left: Vec<Left>,
    pub work: Work,
    /// All events of files of which at least one version was left out because of its content, for [`crate::stay`].
    pub touched: Vec<Event>,
    /// The versions that were left out.
    pub reasons: HashMap<Place, Reason>,
    pub paths: Vec<String>,
}

const NONE: u32 = u32::MAX;

/// A version of a file that is counted, or that is needed to build one.
struct Node {
    place: Place,
    /// The version that this one is counted from: the base of its difference, or, for a version that is stored whole,
    /// the one with which the family before began.
    parent: u32,
    /// Stored whole.
    whole: bool,
    /// Its events: `events[from..to]`.
    from: u32,
    to: u32,
}

/// What is counted, and how.
#[derive(Clone, Copy)]
pub struct Task<'a> {
    pub skip: Skip,
    pub way: Way,
    /// Compare the content of every version with its name.
    pub prove: bool,
    /// Only this piece of text, not all words.
    pub needle: Option<&'a words::Needle>,
    /// Count nothing; only collect the words that stood as a password or a key in any line of any version.
    pub secrets: bool,
}
impl<'a> Task<'a> {
    pub fn new(skip: Skip) -> Task<'a> {
        Task { skip, way: Way::Differences, prove: false, needle: None, secrets: false }
    }
}

pub fn count(store: &Store, walked: Walked, task: Task, p: &Progress) -> Result<Counted, Error> {
    let Walked { mut events, paths, mut left } = walked;
    events.sort_unstable_by_key(|e| (e.blob, e.step));
    let mut nodes = family_tree(store, &events, p)?;
    if task.way == Way::Differences {
        chain_families(&mut nodes, &events);
    }

    // Children behind each other, and the oldest ancestors.
    let mut first = vec![0u32; nodes.len() + 1];
    let mut roots = vec![];
    for (k, n) in nodes.iter().enumerate() {
        match n.parent {
            NONE => roots.push(k as u32),
            q => first[q as usize + 1] += 1,
        }
    }
    // In the order of the pack file, so that neighbours are read one after the other.
    roots.sort_by_cached_key(|&k| store.order(nodes[k as usize].place));
    for k in 1..first.len() {
        first[k] += first[k - 1];
    }
    let mut free = first.clone();
    let mut children = vec![0u32; first[nodes.len()] as usize];
    for (k, n) in nodes.iter().enumerate().filter(|(_, n)| n.parent != NONE) {
        let q = &mut free[n.parent as usize];
        children[*q as usize] = k as u32;
        *q += 1;
    }

    p.start("counting the words", roots.len());
    let parts = each(p, roots.len(), |todo| {
        let mut f = Family::new(store, &nodes, &first, &children, &events, task);
        f.part.least = FULL / HEAPS / p.threads;
        f.part.full = vec![f.part.least; HEAPS];
        while let Some(k) = todo.next() {
            f.run(roots[k])?;
        }
        Ok(f.part)
    })?;
    // A family that goes in a circle has no root. Then somebody is missing here.
    let mut work = Work::default();
    for w in parts.iter().map(|x| x.work) {
        work.versions += w.versions;
        work.whole += w.whole;
        work.text += w.text;
        work.unpacked += w.unpacked;
        work.words += w.words;
    }
    if work.versions != nodes.len() as u64 {
        return Err(Error::Damaged("differences that go in a circle".into()));
    }
    let mut more: HashMap<(u32, Reason), Vec<(u32, i32)>> = HashMap::new();
    for (node, reason) in parts.iter().flat_map(|x| x.left.iter().copied()) {
        let n = &nodes[node as usize];
        for e in &events[n.from as usize..n.to as usize] {
            more.entry((e.path, reason)).or_default().push((e.step, e.n));
        }
    }
    let mut touched = vec![];
    let mut reasons = HashMap::new();
    if !more.is_empty() {
        for (node, reason) in parts.iter().flat_map(|x| x.left.iter().copied()) {
            reasons.insert(nodes[node as usize].place, reason);
        }
        let names: HashSet<u32> = more.keys().map(|k| k.0).collect();
        touched.extend(events.iter().filter(|e| names.contains(&e.path)));
    }
    left.extend(more.into_iter().map(|((p, reason), hits)| Left { path: paths[p as usize].clone(), reason, hits }));
    Ok(Counted { parts, left: in_order(left), work, touched, reasons, paths })
}

/// Finds the base of every version, and the base of that, until all chains end at a version that is stored whole.
fn family_tree(store: &Store, events: &[Event], p: &Progress) -> Result<Vec<Node>, Error> {
    let mut nodes: Vec<Node> = vec![];
    // Number of the node for each object of each pack.
    let mut known: Vec<Vec<u32>> = store.packs().iter().map(|p| vec![NONE; p.count()]).collect();
    for (k, e) in events.iter().enumerate() {
        match nodes.last_mut() {
            Some(n) if n.place == e.blob => n.to += 1,
            _ => {
                if let Place::Packed(pack, at) = e.blob {
                    known[pack as usize][at as usize] = nodes.len() as u32;
                }
                nodes.push(Node { place: e.blob, parent: NONE, whole: true, from: k as u32, to: k as u32 + 1 });
            }
        }
    }
    let mut expected = vec![0; store.packs().len()];
    for n in &nodes {
        if let Place::Packed(pack, _) = n.place {
            expected[pack as usize] += 1;
        }
    }
    for (pack, n) in store.packs().iter().zip(expected) {
        pack.expect(n)?;
    }
    let mut done = 0;
    while done < nodes.len() {
        const TOGETHER: usize = 1024;
        let fresh = &nodes[done..];
        p.start("looking how git stored them", fresh.len().div_ceil(TOGETHER));
        let found = each(p, fresh.len().div_ceil(TOGETHER), |todo| {
            let mut r = Reader::new(store, 0);
            let mut out = vec![];
            while let Some(part) = todo.next() {
                for k in part * TOGETHER..((part + 1) * TOGETHER).min(fresh.len()) {
                    if let Some(e) = r.entry(fresh[k].place)? {
                        if let Some(base) = r.base(fresh[k].place, &e)? {
                            out.push((k, base));
                        }
                    }
                }
            }
            Ok(out)
        })?;
        let end = nodes.len();
        for (k, base) in found.into_iter().flatten() {
            let number = match base {
                Place::Packed(pack, at) => known[pack as usize][at as usize],
                Place::Loose(_) => nodes.iter().position(|n| n.place == base).map_or(NONE, |n| n as u32),
            };
            let number = if number == NONE {
                if let Place::Packed(pack, at) = base {
                    known[pack as usize][at as usize] = nodes.len() as u32;
                }
                nodes.push(Node { place: base, parent: NONE, whole: true, from: 0, to: 0 });
                nodes.len() as u32 - 1
            } else {
                number
            };
            nodes[done + k].parent = number;
            nodes[done + k].whole = false;
        }
        done = end;
    }
    Ok(nodes)
}

/// The families of one file follow each other in time: where one ends, the next one begins with a whole version. Counted
/// alone, each of them would bring all words of the file and take them away again. So the first version of a family is
/// counted from the first version of the family before it. That is the only place where two texts are compared.
fn chain_families(nodes: &mut [Node], events: &[Event]) {
    // The oldest ancestor of each version.
    let mut root: Vec<u32> = (0..nodes.len() as u32).collect();
    for k in 0..nodes.len() {
        let mut path = vec![];
        let mut at = k as u32;
        // A circle ends here, too: its members stay without a root and are missed later.
        while nodes[at as usize].parent != NONE && root[at as usize] == at && path.len() <= nodes.len() {
            path.push(at);
            at = nodes[at as usize].parent;
        }
        let end = root[at as usize];
        path.into_iter().for_each(|q| root[q as usize] = end);
    }
    // When and where each family came first.
    let mut born: HashMap<u32, (u32, u32)> = HashMap::new();
    for (k, n) in nodes.iter().enumerate() {
        for e in events[n.from as usize..n.to as usize].iter().filter(|e| e.n > 0) {
            let x = born.entry(root[k]).or_insert((e.step, e.path));
            *x = (*x).min((e.step, e.path));
        }
    }
    let mut list: Vec<(u32, u32, u32)> = born.into_iter().map(|(root, (step, path))| (path, step, root)).collect();
    list.sort_unstable();
    for (k, two) in list.windows(2).enumerate() {
        // Not without end: a file with ten thousand versions is work for more than one thread.
        if two[0].0 == two[1].0 && k % 64 != 63 && nodes[two[1].2 as usize].parent == NONE {
            nodes[two[1].2 as usize].parent = two[0].2;
        }
    }
}

/// Works through one family after the other.
struct Family<'a> {
    r: Reader<'a>,
    nodes: &'a [Node],
    first: &'a [u32],
    children: &'a [u32],
    events: &'a [Event],
    task: Task<'a>,
    part: Part,
    /// The family in the order "parent before child", each with its depth.
    order: Vec<(u32, u32)>,
    /// Steps at which the number of present descendants changes, for each member of `order`.
    steps: Vec<Vec<(u32, i32)>>,
    /// The text of the current member and of its ancestors.
    texts: Vec<Vec<u8>>,
    out: Vec<bool>,
    stored: Vec<u8>,
    same: Vec<delta::Same>,
    /// Always empty: what a version shares that has no base.
    stored_none: Vec<delta::Same>,
    lines: Lines,
    /// Changes of the current difference: a number for each word, and which words have one.
    sums: Vec<i64>,
    touched: Vec<u32>,
    hits: Vec<Hit>,
    spare: Vec<Hit>,
    tidy: [Vec<Hit>; 2],
}
/// So many hits are held at once by one thread: 8 MB, and the same again while they are sorted.
const MANY: usize = 1 << 19;
/// When the heaps of all threads together have grown to about so many bytes, they are put in order for the first time. It
/// takes time, so smaller histories are left alone.
const FULL: usize = 256 << 20;

/// In order, with one hit for each word and step, and without those that cancel each other.
fn sort(hits: &mut Vec<Hit>, spare: &mut Vec<Hit>) {
    deal(hits, spare);
    hits.dedup_by(|b, a| {
        let same = (a.word, a.step) == (b.word, b.step);
        if same {
            a.n += b.n;
        }
        same
    });
    hits.retain(|h| h.n != 0);
}
/// By word, then by step. Large families have millions of hits, and then it is quicker to deal them out like cards,
/// ten bits at a time from the lowest, than to compare them.
fn deal(hits: &mut Vec<Hit>, spare: &mut Vec<Hit>) {
    if hits.len() < 2000 {
        hits.sort_unstable_by_key(|h| (h.word as u64) << 32 | h.step as u64);
        return;
    }
    let most = |f: fn(&Hit) -> u32| 32 - hits.iter().map(f).fold(0, |a, b| a | b).leading_zeros();
    let (words, steps) = (most(|h| h.word), most(|h| h.step));
    spare.resize(hits.len(), Hit { word: 0, step: 0, n: 0 });
    for low in (0..words + steps).step_by(10) {
        let digit = |h: &Hit| (((h.word as u64) << steps | h.step as u64) >> low) as usize & 1023;
        let mut places = [0usize; 1024];
        hits.iter().for_each(|h| places[digit(h)] += 1);
        let mut at = 0;
        for p in &mut places {
            (*p, at) = (at, at + *p);
        }
        for h in hits.iter() {
            let p = &mut places[digit(h)];
            spare[*p] = *h;
            *p += 1;
        }
        std::mem::swap(hits, spare);
    }
}

impl<'a> Family<'a> {
    fn new(
        store: &'a Store,
        nodes: &'a [Node],
        first: &'a [u32],
        children: &'a [u32],
        events: &'a [Event],
        task: Task<'a>,
    ) -> Self {
        Family {
            r: Reader::new(store, 0),
            nodes,
            first,
            children,
            events,
            task,
            part: Part::default(),
            order: vec![],
            steps: vec![],
            texts: vec![],
            out: vec![],
            stored: vec![],
            same: vec![],
            stored_none: vec![],
            lines: Lines::default(),
            sums: vec![],
            touched: vec![],
            hits: vec![],
            spare: vec![],
            tidy: Default::default(),
        }
    }
    fn kids(&self, n: u32) -> &'a [u32] {
        &self.children[self.first[n as usize] as usize..self.first[n as usize + 1] as usize]
    }

    fn run(&mut self, root: u32) -> Result<(), Error> {
        // Parents before children.
        self.order.clear();
        let mut todo = vec![(root, 0)];
        while let Some((n, depth)) = todo.pop() {
            self.order.push((n, depth));
            // The next family comes last. Then the text before it is not needed any more.
            let next = |c: &&u32| self.nodes[**c as usize].whole;
            todo.extend(self.kids(n).iter().filter(next).map(|&c| (c, depth + 1)));
            todo.extend(self.kids(n).iter().filter(|c| !next(c)).map(|&c| (c, depth + 1)));
        }
        self.presence();
        for k in 0..self.order.len() {
            self.member(k)?;
            // A file with many thousand versions. What is put away in several parts adds up later.
            if self.hits.len() > MANY {
                self.put_away();
            }
        }
        self.put_away();
        Ok(())
    }

    /// Sorts what was found and packs it into the heaps.
    fn put_away(&mut self) {
        // Many changes meet here again: what one member adds, its neighbour takes away.
        sort(&mut self.hits, &mut self.spare);
        for of_word in self.hits.chunk_by(|a, b| a.word == b.word) {
            let k = heap(self.part.words.get(of_word[0].word));
            self.part.add(k, of_word);
            if self.part.heaps[k].len() > self.part.full[k] {
                self.part.tidy(k, &mut self.tidy);
            }
        }
        self.hits.clear();
        self.hits.shrink_to(MANY);
        self.spare.shrink_to(MANY);
    }

    /// Adds the events of the children to those of the parents, from the leaves to the root.
    fn presence(&mut self) {
        self.steps.iter_mut().for_each(Vec::clear);
        self.steps.resize_with(self.order.len().max(self.steps.len()), Vec::new);
        // Where the parent of a member stands: the last one before it with a smaller depth.
        let mut parents = Vec::with_capacity(self.order.len());
        let mut path: Vec<usize> = vec![];
        for (k, &(_, depth)) in self.order.iter().enumerate() {
            path.truncate(depth as usize);
            parents.push(path.last().copied());
            path.push(k);
        }
        for k in (0..self.order.len()).rev() {
            let n = &self.nodes[self.order[k].0 as usize];
            let mut mine = std::mem::take(&mut self.steps[k]);
            mine.extend(self.events[n.from as usize..n.to as usize].iter().map(|e| (e.step, e.n)));
            mine.sort_unstable();
            mine.dedup_by(|b, a| {
                let same = a.0 == b.0;
                if same {
                    a.1 += b.1;
                }
                same
            });
            mine.retain(|x| x.1 != 0);
            if let (Some(q), Way::Differences) = (parents[k], self.task.way) {
                self.steps[q].extend_from_slice(&mine);
            }
            self.steps[k] = mine;
        }
    }

    fn member(&mut self, k: usize) -> Result<(), Error> {
        let (number, depth) = (self.order[k].0, self.order[k].1 as usize);
        let place = self.nodes[number as usize].place;
        self.part.work.versions += 1;
        self.part.work.whole += self.nodes[number as usize].whole as u64;
        if self.texts.len() <= depth {
            self.texts.resize_with(depth + 1, Vec::new);
        }
        self.out.truncate(depth);
        let mut text = std::mem::take(&mut self.texts[depth]);
        let mut size = None;
        if self.nodes[number as usize].whole {
            // Nobody needs the rest of a picture or a huge file that is not counted.
            let alone = !self.task.prove && self.kids(number).iter().all(|&c| self.nodes[c as usize].whole);
            let whole = self.r.entry(place)?.map(|e| e.size as usize).filter(|s| *s > 4 * HEAD);
            let peek = if alone && self.task.skip.has(Reason::Binary) { whole.map(|_| HEAD) } else { None };
            self.r.stored_part(place, &mut text, peek)?;
            if peek.is_some() && self.task.skip.content(&text, whole.unwrap_or(0)).is_none() {
                self.r.stored(place, &mut text)?;
            } else if peek.is_some() {
                size = whole;
            }
            self.part.work.unpacked += text.len() as u64;
            if depth > 0 && size.is_none() && !self.out[depth - 1] {
                self.lines.same(&self.texts[depth - 1], &text, &mut self.same);
            }
        } else {
            self.r.stored(place, &mut self.stored)?;
            self.part.work.unpacked += self.stored.len() as u64;
            delta::apply(&self.texts[depth - 1], &self.stored, &mut text, &mut self.same)?;
        }
        if self.task.prove {
            let id = self.r.store.name(place);
            if grepback_git::hash::name_of(self.r.store.kind, "blob", &text) != id {
                return Err(Error::Damaged(format!("the content of {} does not fit its name", id.short())));
            }
        }
        let size = size.unwrap_or(text.len());
        self.part.work.text += size as u64;
        let reason = self.task.skip.content(&text[..text.len().min(HEAD.max(8000))], size);
        if let Some(reason) = reason {
            self.part.left.push((number, reason));
        }
        self.out.push(reason.is_some());

        if self.task.secrets {
            if reason.is_none() && !self.steps[k].is_empty() {
                let known = depth > 0 && !self.out[depth - 1];
                new_lines(&text, if known { &mut self.same } else { &mut self.stored_none }, &mut |line| {
                    crate::secret::words_of(line, &mut |w| {
                        self.part.secrets.insert(w.to_vec());
                    })
                });
            }
        } else if !self.steps[k].is_empty() {
            let (words, sums, touched) = (&mut self.part.words, &mut self.sums, &mut self.touched);
            let mut seen = 0;
            let mut note = |w: &[u8], n: i32| {
                let id = words.number(w) as usize;
                if id >= sums.len() {
                    sums.resize((id + 1).next_power_of_two(), 0);
                }
                if sums[id] == 0 {
                    touched.push(id as u32);
                }
                sums[id] += n as i64;
                seen += 1;
            };
            // What the base had, or nothing, when the base is not counted.
            let base = (depth > 0 && self.task.way == Way::Differences && !self.out[depth - 1])
                .then(|| &self.texts[depth - 1]);
            if let Some(needle) = self.task.needle {
                let n = match (base, reason.is_none()) {
                    (Some(base), true) => needle.change(base, &text, &mut self.same),
                    (Some(base), false) => -needle.count(base),
                    (None, true) => needle.count(&text),
                    (None, false) => 0,
                };
                if n != 0 {
                    self.part.needle.extend(self.steps[k].iter().map(|&(step, m)| (step, n * m as i64)));
                }
                self.texts[depth] = text;
                return Ok(());
            }
            match (base, reason.is_none()) {
                (Some(base), true) => words::changed(base, &text, &mut self.same, &mut note),
                (Some(base), false) => words::all(base, &mut |w| note(w, -1)),
                (None, true) => words::all(&text, &mut |w| note(w, 1)),
                (None, false) => {}
            }
            self.part.work.words += seen;
            for word in self.touched.drain(..) {
                let n = std::mem::take(&mut self.sums[word as usize]);
                if n != 0 {
                    self.hits.extend(self.steps[k].iter().map(|&(step, m)| Hit { word, step, n: n * m as i64 }));
                }
            }
        }
        if self.nodes[number as usize].whole && depth > 0 {
            self.texts[depth - 1] = Vec::new();
        }
        self.texts[depth] = text;
        Ok(())
    }
}
const _: () = assert!(LARGE > 4 * HEAD);

/// Gives every line that is not copied whole from the version before.
fn new_lines(text: &[u8], same: &mut [delta::Same], give: &mut impl FnMut(&[u8])) {
    same.sort_unstable_by_key(|s| s.new);
    let (mut done, mut hole) = (0, 0);
    for (from, to) in same.iter().map(|s| (s.new, s.new + s.len)).chain([(text.len(), text.len())]) {
        // From the start of the line in which the hole begins to the end of the line in which it ends. Where two copies
        // meet without a hole, a new line can stand, too.
        let start = text[..hole.min(from)].iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1).max(done);
        let whole = from == 0 || text[from - 1] == b'\n';
        let end = match text[from..].iter().position(|b| *b == b'\n') {
            _ if whole => from,
            Some(n) => from + n + 1,
            None => text.len(),
        };
        if start < end {
            text[start..end].split(|b| *b == b'\n').filter(|l| !l.is_empty()).for_each(&mut *give);
            done = end;
        }
        hole = hole.max(to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_that_are_new() {
        let s = |new, len| delta::Same { old: 0, new, len };
        let get = |same: &mut Vec<delta::Same>| {
            let mut out = vec![];
            new_lines(b"one\ntwo\nthree\nfour", same, &mut |l| out.push(String::from_utf8(l.to_vec()).unwrap()));
            out
        };
        assert_eq!(get(&mut vec![]), ["one", "two", "three", "four"]);
        // The last line may have gone on in the version before.
        assert_eq!(get(&mut vec![s(8, 10), s(0, 5)]), ["two", "four"]);
        assert_eq!(get(&mut vec![s(0, 10), s(10, 8)]), ["three", "four"]);
    }
    /// A heap that is put in order again and again says the same as before, in fewer bytes.
    #[test]
    fn a_tidy_heap_says_the_same() {
        let read = |p: &Part| {
            let mut sums: HashMap<(i64, u32), i64> = HashMap::new();
            let mut t = pack::Take::new(&p.heaps[3]);
            let mut word = 0;
            while !t.is_empty() {
                word += t.signed();
                let mut before = 0;
                for _ in 0..t.number() {
                    let (step, n) = t.hit(&mut before);
                    *sums.entry((word, step)).or_default() += n;
                }
            }
            sums.retain(|_, n| *n != 0);
            sums
        };
        let (mut a, mut b) = (Part::default(), Part::default());
        let mut dice = crate::words::tests::Dice(5);
        for round in 0..3000 {
            let mut run: Vec<Hit> =
                (0..1 + dice.to(4)).map(|_| Hit { word: dice.to(40) as u32, step: dice.to(90) as u32, n: 1 }).collect();
            let n = [1, -1, 1, -300][dice.to(4)];
            run.iter_mut().for_each(|h| (h.word, h.n) = (round % 40, n));
            sort(&mut run, &mut vec![]);
            a.add(3, &run);
            b.add(3, &run);
            if dice.to(400) == 0 {
                b.tidy(3, &mut Default::default());
            }
        }
        b.tidy(3, &mut Default::default());
        assert_eq!(read(&a), read(&b));
        assert!(b.heaps[3].len() * 3 < a.heaps[3].len());
    }
    #[test]
    fn both_ways_to_sort_are_the_same() {
        let mut dice = crate::words::tests::Dice(3);
        for (words, steps) in [(1, 1), (5, 100_000), (300_000, 7), (u32::MAX as usize, u32::MAX as usize)] {
            let mut a: Vec<Hit> = (0..5000)
                .map(|n| Hit { word: dice.to(words) as u32, step: dice.to(steps) as u32, n: n as i64 })
                .collect();
            let mut b = a.clone();
            b.sort_by_key(|h| (h.word, h.step));
            deal(&mut a, &mut vec![]);
            assert_eq!(a, b);
        }
    }
}
