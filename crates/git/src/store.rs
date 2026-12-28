//! All objects of a repository, wherever they lie: packs, single files, and the stores of other repositories
//! that this one borrows from ("alternates").

use crate::inflate::Inflater;
use crate::object::{Commit, Kind};
use crate::pack::{be32, be64, Base, Entry, Names, Pack, Window};
use crate::{damaged, delta, io, Error, Oid, OidKind, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Where an object lies. Small, because there can be millions.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Place {
    /// Number of the pack, position in its index.
    Packed(u32, u32),
    /// Number in the list of single files.
    Loose(u32),
}

pub struct Store {
    pub kind: OidKind,
    packs: Vec<Pack>,
    /// Name, folder. Sorted by name.
    loose: Vec<(Oid, u32)>,
    folders: Vec<PathBuf>,
    midx: Vec<Midx>,
    /// Some objects were left on the server on purpose ("partial clone").
    pub partial: bool,
}

impl Store {
    /// Opens a folder `objects` and all stores that it borrows from.
    pub fn open(objects: &Path, kind: OidKind) -> Result<Store> {
        let mut s = Store { kind, packs: vec![], loose: vec![], folders: vec![], midx: vec![], partial: false };
        s.add(objects, 0)?;
        s.loose.sort_unstable_by_key(|x| x.0);
        s.loose.dedup_by_key(|x| x.0);
        Ok(s)
    }
    fn add(&mut self, objects: &Path, depth: usize) -> Result<()> {
        let objects = &std::fs::canonicalize(objects).map_err(io(objects))?;
        if self.folders.contains(objects) {
            return Ok(());
        }
        let number = self.folders.len() as u32;
        self.folders.push(objects.clone());
        for entry in std::fs::read_dir(objects).map_err(io(objects))?.flatten() {
            let folder = entry.file_name();
            let Some(two) = folder.to_str().filter(|n| n.len() == 2) else { continue };
            for file in std::fs::read_dir(entry.path()).into_iter().flatten().flatten() {
                let id = file.file_name().to_str().and_then(|rest| Oid::from_hex(&format!("{two}{rest}"), self.kind));
                self.loose.extend(id.map(|id| (id, number)));
            }
        }
        let dir = objects.join("pack");
        let mut names: Vec<PathBuf> =
            std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        names.sort();
        let before = self.packs.len();
        for p in &names {
            match p.extension().and_then(|e| e.to_str()) {
                Some("idx") if p.with_extension("pack").exists() => self.packs.push(Pack::open(p, self.kind)?),
                Some("promisor") => self.partial = true,
                _ => {}
            }
        }
        // The multi-pack index only makes the search quicker. When it does not fit, it is not used.
        self.midx.extend(Midx::open(&dir, self.kind, &self.packs[before..], before as u32));
        let list = objects.join("info/alternates");
        if let Ok(text) = std::fs::read_to_string(&list) {
            if depth >= 5 {
                return damaged("too many object stores that borrow from each other");
            }
            for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
                self.add(&objects.join(line), depth + 1)?;
            }
        }
        Ok(())
    }
    pub fn packs(&self) -> &[Pack] {
        &self.packs
    }
    /// A number to sort by: the order in which objects lie on the disk. Single files come last.
    pub fn order(&self, p: Place) -> (u32, u64) {
        match p {
            Place::Packed(pack, at) => (pack, self.packs[pack as usize].place(at as usize)),
            Place::Loose(k) => (u32::MAX, k as u64),
        }
    }
    pub fn loose_count(&self) -> usize {
        self.loose.len()
    }
    pub fn has_midx(&self) -> bool {
        !self.midx.is_empty()
    }
    pub fn name(&self, p: Place) -> Oid {
        match p {
            Place::Packed(k, at) => self.packs[k as usize].name(at as usize),
            Place::Loose(k) => self.loose[k as usize].0,
        }
    }
    pub fn find(&self, id: &Oid) -> Option<Place> {
        for m in &self.midx {
            if let Some(p) = m.find(id, &self.packs) {
                return Some(p);
            }
        }
        for (k, p) in self.packs.iter().enumerate() {
            if self.midx.iter().any(|m| m.packs.contains(&(k as u32))) {
                continue;
            }
            if let Some(at) = p.find(id) {
                return Some(Place::Packed(k as u32, at as u32));
            }
        }
        self.loose.binary_search_by_key(id, |x| x.0).ok().map(|k| Place::Loose(k as u32))
    }
    /// Objects whose name starts with these hex digits (four or more). At most three are given back.
    pub fn starting_with(&self, digits: &str) -> Vec<Oid> {
        let n = 2 * self.kind.bytes();
        if digits.len() < 4 || digits.len() > n {
            return vec![];
        }
        let fill = |c: &str| Oid::from_hex(&format!("{digits}{}", c.repeat(n - digits.len())), self.kind);
        let (Some(low), Some(high)) = (fill("0"), fill("f")) else { return vec![] };
        let mut found: Vec<Oid> = vec![];
        for p in &self.packs {
            found.extend(p.starting_with(&low, &high).take(3).map(|at| p.name(at)));
        }
        let from = self.loose.partition_point(|x| x.0 < low);
        found.extend(self.loose[from..].iter().map(|x| x.0).take_while(|id| *id <= high).take(3));
        found.sort_unstable();
        found.dedup();
        found.truncate(3);
        found
    }
}

/// Reads objects. Each thread has its own.
pub struct Reader<'s> {
    pub store: &'s Store,
    z: Inflater,
    window: Window,
    delta: Vec<u8>,
    same: Vec<delta::Same>,
    cache: Cache,
}
impl<'s> Reader<'s> {
    /// `memory`: how many bytes of unpacked objects it may remember.
    pub fn new(store: &'s Store, memory: usize) -> Self {
        Reader {
            store,
            z: Inflater::default(),
            window: Window::default(),
            delta: vec![],
            same: vec![],
            cache: Cache { limit: memory / 2, ..Default::default() },
        }
    }
    pub fn find(&self, id: &Oid) -> Result<Place> {
        self.store.find(id).ok_or(Error::Missing(*id, self.store.kind))
    }
    /// How the object is stored, without unpacking it. A single file counts as stored whole.
    pub fn entry(&mut self, p: Place) -> Result<Option<Entry>> {
        let Place::Packed(k, at) = p else { return Ok(None) };
        let pack = &self.store.packs[k as usize];
        pack.entry(pack.place(at as usize), &mut self.window).map(Some)
    }
    /// The object that this one is a difference to.
    pub fn base(&self, p: Place, e: &Entry) -> Result<Option<Place>> {
        let Place::Packed(k, _) = p else { return Ok(None) };
        let pack = &self.store.packs[k as usize];
        match e.base {
            Base::None => Ok(None),
            Base::At(place) => match pack.at_place(place) {
                Some((at, _)) => Ok(Some(Place::Packed(k, at as u32))),
                None => damaged(format!("{}: a difference to nothing at byte {place}", pack.path.display())),
            },
            Base::Named(id) => match pack.find(&id) {
                Some(at) => Ok(Some(Place::Packed(k, at as u32))),
                None => self.find(&id).map(Some),
            },
        }
    }
    /// The stored bytes: the object itself, or the difference to its base. `Some(kind)` when it is stored whole.
    pub fn stored(&mut self, p: Place, out: &mut Vec<u8>) -> Result<Option<Kind>> {
        self.stored_part(p, out, None)
    }
    /// Like `stored`, but of a packed object that is larger than `peek` only so many bytes.
    pub fn stored_part(&mut self, p: Place, out: &mut Vec<u8>, peek: Option<usize>) -> Result<Option<Kind>> {
        match p {
            Place::Packed(k, at) => {
                let pack = &self.store.packs[k as usize];
                Ok(pack.unpack(pack.place(at as usize), &mut self.window, &mut self.z, out, peek)?.kind)
            }
            Place::Loose(k) => self.single_file(k, out).map(Some),
        }
    }
    fn single_file(&mut self, k: u32, out: &mut Vec<u8>) -> Result<Kind> {
        let (id, folder) = self.store.loose[k as usize];
        let hex = id.hex(self.store.kind);
        let path = self.store.folders[folder as usize].join(&hex[..2]).join(&hex[2..]);
        let packed = std::fs::read(&path).map_err(io(&path))?;
        let wrong = |s: &str| Error::Damaged(format!("{}: {s}", path.display()));
        let most = (packed.len() as u64 * crate::inflate::MOST).min(1 << 40) as usize;
        self.z.open(&packed, out, most).map_err(|e| wrong(&e.to_string()))?;
        let Some(end) = out.iter().take(40).position(|&b| b == 0) else { return Err(wrong("no head")) };
        let head = &out[..end];
        let space = head.iter().position(|&b| b == b' ').unwrap_or(0);
        let size = std::str::from_utf8(&head[(space + 1).min(end)..]).ok().and_then(|s| s.parse::<usize>().ok());
        let kind = Kind::from_name(&head[..space]).ok_or_else(|| wrong("unknown kind of object"))?;
        if size != Some(out.len() - end - 1) {
            return Err(wrong("the size is wrong"));
        }
        out.drain(..=end);
        Ok(kind)
    }
    /// A whole object, with all differences applied.
    pub fn object(&mut self, p: Place) -> Result<(Kind, Rc<Vec<u8>>)> {
        if let Some(x) = self.cache.get(p) {
            return Ok(x);
        }
        // Down to an object that is stored whole or remembered ...
        let mut chain = vec![];
        let mut here = p;
        let (kind, mut data) = loop {
            if let Some(x) = self.cache.get(here) {
                break x;
            }
            let entry = self.entry(here)?;
            let base = match &entry {
                Some(e) => self.base(here, e)?,
                None => None,
            };
            match base {
                None => {
                    let mut out = vec![];
                    let kind = self.stored(here, &mut out)?;
                    let Some(kind) = kind else { return damaged("a difference without a base") };
                    let x = (kind, Rc::new(out));
                    self.cache.put(here, &x);
                    break x;
                }
                Some(b) => {
                    chain.push(here);
                    // git makes no chain longer than 4,095. A longer one goes in a circle.
                    if chain.len() > 5000 {
                        return damaged("differences that go in a circle");
                    }
                    here = b;
                }
            }
        };
        // ... and back up again.
        while let Some(q) = chain.pop() {
            let mut stored = std::mem::take(&mut self.delta);
            self.stored(q, &mut stored)?;
            let mut out = vec![];
            let done = delta::apply(&data, &stored, &mut out, &mut self.same);
            self.delta = stored;
            done?;
            data = Rc::new(out);
            self.cache.put(q, &(kind, data.clone()));
        }
        Ok((kind, data))
    }
    pub fn by_name(&mut self, id: &Oid) -> Result<(Kind, Rc<Vec<u8>>)> {
        self.object(self.find(id)?)
    }
    pub fn commit(&mut self, id: &Oid) -> Result<Commit> {
        match self.by_name(id)? {
            (Kind::Commit, data) => Commit::parse(&data, self.store.kind),
            (k, _) => damaged(format!("{} should be a commit and is a {}", id.short(), k.name())),
        }
    }
    pub fn tree(&mut self, id: &Oid) -> Result<Rc<Vec<u8>>> {
        match self.by_name(id)? {
            (Kind::Tree, data) => Ok(data),
            (k, _) => damaged(format!("{} should be a folder and is a {}", id.short(), k.name())),
        }
    }
}

/// Remembers objects in two generations: when the young one is full, it becomes the old one, and the old one is forgotten.
#[derive(Default)]
struct Cache {
    young: HashMap<Place, (Kind, Rc<Vec<u8>>)>,
    old: HashMap<Place, (Kind, Rc<Vec<u8>>)>,
    size: usize,
    limit: usize,
}
impl Cache {
    fn get(&mut self, p: Place) -> Option<(Kind, Rc<Vec<u8>>)> {
        if let Some(x) = self.young.get(&p) {
            return Some(x.clone());
        }
        let x = self.old.remove(&p)?;
        self.put(p, &x);
        Some(x)
    }
    fn put(&mut self, p: Place, x: &(Kind, Rc<Vec<u8>>)) {
        let n = x.1.len() + 100;
        if n > self.limit {
            return;
        }
        if self.size + n > self.limit {
            self.old = std::mem::take(&mut self.young);
            self.size = 0;
        }
        self.size += n;
        self.young.insert(p, x.clone());
    }
}

/// One table over all packs of a folder.
struct Midx {
    bytes: Vec<u8>,
    names: Names,
    places: usize,
    large: Option<(usize, usize)>,
    /// Its own numbers of the packs, translated into ours.
    packs: Vec<u32>,
}
impl Midx {
    fn open(dir: &Path, kind: OidKind, packs: &[Pack], first: u32) -> Option<Midx> {
        let b = std::fs::read(dir.join("multi-pack-index")).ok()?;
        let h = kind.bytes();
        let version = if kind == OidKind::Sha1 { 1 } else { 2 };
        if b.len() < 12 + h || !b.starts_with(b"MIDX") || !(1..=2).contains(&b[4]) || b[5] != version || b[7] != 0 {
            return None;
        }
        let (chunks, count_packs) = (b[6] as usize, be32(&b, 8) as usize);
        if b.len() < 12 + 12 * (chunks + 1) {
            return None;
        }
        let find = |id: &[u8; 4]| {
            (0..chunks).map(|k| 12 + 12 * k).find(|&at| &b[at..at + 4] == id).and_then(|at| {
                let (from, to) = (be64(&b, at + 4), be64(&b, at + 16));
                (from <= to && to <= b.len() as u64).then_some((from as usize, (to - from) as usize))
            })
        };
        let (pnam, oidf, oidl, ooff) = (find(b"PNAM")?, find(b"OIDF")?, find(b"OIDL")?, find(b"OOFF")?);
        if oidf.1 < 1024 {
            return None;
        }
        let count = be32(&b, oidf.0 + 1020) as usize;
        let names = Names { fanout: oidf.0, first: oidl.0, step: h, width: h, count };
        if oidl.1 < count.checked_mul(h)? || ooff.1 < count.checked_mul(8)? || !names.check(&b) {
            return None;
        }
        let mut ours = vec![];
        for name in b[pnam.0..pnam.0 + pnam.1].split(|&c| c == 0).filter(|n| !n.is_empty()).take(count_packs) {
            let name = Path::new(std::str::from_utf8(name).ok()?).with_extension("pack");
            let k = packs.iter().position(|p| p.path.file_name() == Some(name.as_os_str()))?;
            ours.push(first + k as u32);
        }
        let large = find(b"LOFF").map(|(at, n)| (at, n / 8));
        (ours.len() == count_packs).then_some(Midx { names, places: ooff.0, large, packs: ours, bytes: b })
    }
    fn find(&self, id: &Oid, packs: &[Pack]) -> Option<Place> {
        let at = self.names.find(&self.bytes, id)?;
        let k = *self.packs.get(be32(&self.bytes, self.places + 8 * at) as usize)?;
        let mut place = be32(&self.bytes, self.places + 8 * at + 4) as u64;
        if let (Some((from, n)), true) = (self.large, place >> 31 == 1) {
            let row = (place & 0x7FFF_FFFF) as usize;
            place = if row < n { be64(&self.bytes, from + 8 * row) } else { return None };
        }
        let pack = &packs[k as usize];
        let (at, _) = pack.at_place(place)?;
        // A wrong table must not give a wrong object.
        (pack.name(at) == *id).then_some(Place::Packed(k, at as u32))
    }
}
