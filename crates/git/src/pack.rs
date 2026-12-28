//! One pack: thousands or millions of objects in one file, most of them stored as the difference to another one.
//! Beside it lie the index (`.idx`: names, places, checksums) and often its mirror (`.rev`: the order in the file).

use crate::inflate::Inflater;
use crate::{check, damaged, io, Kind, Oid, OidKind, Result};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// What another object this one is a difference to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    /// Stored whole.
    None,
    /// The object that starts at this byte of the same pack.
    At(u64),
    /// The object with this name.
    Named(Oid),
}

/// The head of one object in a pack.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// `None` for a difference: its kind is that of its base.
    pub kind: Option<Kind>,
    /// Bytes after unpacking: of the object itself, or of the difference.
    pub size: u64,
    pub base: Base,
    /// Length of the head. The packed bytes start behind it.
    head: usize,
}

pub struct Pack {
    pub path: PathBuf,
    /// Tells packs apart without comparing paths.
    number: usize,
    file: File,
    /// Without the checksum at the end.
    end: u64,
    /// The whole file, when so much of it is needed that single reads would cost more.
    whole: OnceLock<Vec<u8>>,
    index: Index,
    /// Positions in the index in the order of the pack file.
    by_place: Vec<u32>,
}

impl Pack {
    /// Opens a pack by the path of its index.
    pub fn open(index: &Path, kind: OidKind) -> Result<Pack> {
        let path = index.with_extension("pack");
        let file = File::open(&path).map_err(io(&path))?;
        let len = file.metadata().map_err(io(&path))?.len();
        let mut head = [0; 12];
        read_at(&file, 0, &mut head).map_err(io(&path))?;
        let version = be32(&head, 4);
        if &head[..4] != b"PACK" || !(2..=3).contains(&version) || len < 12 + kind.bytes() as u64 {
            return damaged(format!("{} is no pack that git writes", path.display()));
        }
        let index = Index::open(index, kind)?;
        if index.count as u32 != be32(&head, 8) {
            return damaged(format!("{} and its index do not belong together", path.display()));
        }
        let end = len - kind.bytes() as u64;
        let by_place = index.order(&path.with_extension("rev"));
        if let Some(&last) = by_place.last() {
            if index.place(last as usize) >= end {
                return damaged(format!("{} is cut off", path.display()));
            }
        }
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        Ok(Pack {
            path,
            number: NEXT.fetch_add(1, Ordering::Relaxed),
            file,
            end,
            whole: OnceLock::new(),
            index,
            by_place,
        })
    }
    pub fn count(&self) -> usize {
        self.index.count
    }
    /// Says that so many objects will be read. They lie all over the file, so for many of them it is quicker to
    /// read the file once from start to end. Files over 512 MB stay on the disk.
    pub fn expect(&self, objects: usize) -> Result<()> {
        if self.end <= 512 << 20 && objects as u64 * 2 * STEP > self.end && self.whole.get().is_none() {
            let mut all = vec![0; self.end as usize];
            read_at(&self.file, 0, &mut all).map_err(io(&self.path))?;
            let _ = self.whole.set(all);
        }
        Ok(())
    }
    pub fn name(&self, at: usize) -> Oid {
        self.index.name(at)
    }
    /// Where the name stands in the index.
    pub fn find(&self, id: &Oid) -> Option<usize> {
        self.index.find(id)
    }
    /// All positions whose name starts with these hex digits.
    pub fn starting_with(&self, low: &Oid, high: &Oid) -> std::ops::Range<usize> {
        self.index.lower(low)..self.index.upper(high)
    }
    pub fn place(&self, at: usize) -> u64 {
        self.index.place(at)
    }
    /// The object that starts at this byte, and where the next one starts.
    pub fn at_place(&self, place: u64) -> Option<(usize, u64)> {
        let k = self.by_place.partition_point(|&p| self.index.place(p as usize) < place);
        let at = *self.by_place.get(k)? as usize;
        if self.index.place(at) != place {
            return None;
        }
        let end = self.by_place.get(k + 1).map_or(self.end, |&p| self.index.place(p as usize));
        Some((at, end))
    }
    /// The head of an object, without unpacking it.
    pub fn entry(&self, place: u64, w: &mut Window) -> Result<Entry> {
        let n = (self.end.saturating_sub(place)).min(48) as usize;
        let b = w.get(self, place, n)?;
        parse_head(b, place, self.index.kind)
    }
    /// The stored bytes of an object: the object itself, or the difference. The checksum in the index is compared.
    /// With `peek` only the first bytes of a larger object are unpacked.
    pub fn unpack(
        &self,
        place: u64,
        w: &mut Window,
        z: &mut Inflater,
        out: &mut Vec<u8>,
        peek: Option<usize>,
    ) -> Result<Entry> {
        let Some((at, end)) = self.at_place(place) else {
            return damaged(format!("{}: nothing starts at byte {place}", self.path.display()));
        };
        let all = w.get(self, place, (end - place) as usize)?;
        let wrong = |e: crate::Error| match e {
            crate::Error::Damaged(s) => crate::Error::Damaged(format!("{} at byte {place}: {s}", self.path.display())),
            e => e,
        };
        if self.index.checksum(at).is_some_and(|sum| sum != check::crc32(all)) {
            return Err(wrong(crate::Error::Damaged("the checksum of the packed bytes is wrong".into())));
        }
        let e = parse_head(all, place, self.index.kind).map_err(wrong)?;
        match peek {
            Some(_) if !crate::inflate::possible(all.len(), e.size) => {
                return Err(wrong(crate::Error::Damaged("it claims to be larger than its packed bytes allow".into())))
            }
            Some(n) if e.size > n as u64 => z.peek(&all[e.head..], out, n),
            _ => drop(z.exact(&all[e.head..], out, e.size as usize).map_err(wrong)?),
        }
        Ok(e)
    }
}

fn parse_head(b: &[u8], place: u64, kind: OidKind) -> Result<Entry> {
    const SHORT: &str = "the head of a packed object is wrong";
    let Some(&first) = b.first() else { return damaged(SHORT) };
    let (mut i, mut shift, mut size, mut c) = (1, 4, (first & 15) as u64, first);
    while c & 128 != 0 {
        let Some(&next) = b.get(i) else { return damaged(SHORT) };
        c = next;
        if shift > 53 {
            return damaged(SHORT);
        }
        size |= ((c & 127) as u64) << shift;
        shift += 7;
        i += 1;
    }
    let (kind, base) = match first >> 4 & 7 {
        1 => (Some(Kind::Commit), Base::None),
        2 => (Some(Kind::Tree), Base::None),
        3 => (Some(Kind::Blob), Base::None),
        4 => (Some(Kind::Tag), Base::None),
        6 => {
            let mut back = 0u64;
            loop {
                let Some(&c) = b.get(i) else { return damaged(SHORT) };
                i += 1;
                if back >> 56 != 0 {
                    return damaged(SHORT);
                }
                back = back << 7 | (c & 127) as u64;
                if c < 128 {
                    break;
                }
                back += 1;
            }
            if back == 0 || back >= place {
                return damaged(SHORT);
            }
            (None, Base::At(place - back))
        }
        7 => {
            let Some(name) = b.get(i..i + kind.bytes()) else { return damaged(SHORT) };
            i += kind.bytes();
            (None, Base::Named(Oid::new(name)))
        }
        _ => return damaged(SHORT),
    };
    Ok(Entry { kind, size, base, head: i })
}

/// Pieces of packs in memory. An object and its base often lie close together, but not always behind each other,
/// so several pieces are kept. A piece starts at a multiple of `STEP` and is twice as long: every object of at most
/// `STEP` bytes lies whole in one piece.
pub struct Window {
    pieces: Vec<Piece>,
    large: Vec<u8>,
}
#[derive(Default)]
struct Piece {
    /// Number of the pack, 0: empty.
    of: usize,
    start: u64,
    buf: Vec<u8>,
}
const STEP: u64 = 4 << 10;
const PIECES: usize = 32;

impl Default for Window {
    fn default() -> Self {
        Window { pieces: (0..PIECES).map(|_| Piece::default()).collect(), large: vec![] }
    }
}
impl Window {
    fn get<'a>(&'a mut self, pack: &'a Pack, at: u64, len: usize) -> Result<&'a [u8]> {
        if at.saturating_add(len as u64) > pack.end {
            return damaged(format!("{} is cut off", pack.path.display()));
        }
        if let Some(all) = pack.whole.get() {
            return Ok(&all[at as usize..at as usize + len]);
        }
        if len as u64 > STEP {
            self.large.resize(len, 0);
            read_at(&pack.file, at, &mut self.large).map_err(io(&pack.path))?;
            return Ok(&self.large);
        }
        let start = at / STEP * STEP;
        let p = &mut self.pieces[(at / STEP) as usize % PIECES];
        if p.of != pack.number || p.start != start {
            p.of = 0;
            p.buf.resize((2 * STEP).min(pack.end - start) as usize, 0);
            read_at(&pack.file, start, &mut p.buf).map_err(io(&pack.path))?;
            (p.of, p.start) = (pack.number, start);
        }
        let from = (at - start) as usize;
        Ok(&p.buf[from..from + len])
    }
}

/// Reads from a place in a file without moving anything that others could see.
#[cfg(unix)]
pub fn read_at(f: &File, at: u64, to: &mut [u8]) -> std::io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(f, to, at)
}
#[cfg(windows)]
pub fn read_at(f: &File, mut at: u64, mut to: &mut [u8]) -> std::io::Result<()> {
    while !to.is_empty() {
        let n = std::os::windows::fs::FileExt::seek_read(f, to, at)?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        at += n as u64;
        to = &mut to[n..];
    }
    Ok(())
}

pub(crate) fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
pub(crate) fn be64(b: &[u8], at: usize) -> u64 {
    (be32(b, at) as u64) << 32 | be32(b, at + 4) as u64
}

/// A sorted table of names with a first step by the first byte. Used by `.idx` files and by the multi-pack index.
pub(crate) struct Names {
    pub fanout: usize,
    pub first: usize,
    pub step: usize,
    pub width: usize,
    pub count: usize,
}
impl Names {
    pub fn get<'a>(&self, b: &'a [u8], at: usize) -> &'a [u8] {
        let from = self.first + at * self.step;
        &b[from..from + self.width]
    }
    /// The numbers must grow, otherwise a search could leave the table.
    pub fn check(&self, b: &[u8]) -> bool {
        let f: Vec<usize> = (0..256).map(|k| be32(b, self.fanout + 4 * k) as usize).collect();
        f.windows(2).all(|w| w[0] <= w[1]) && f[255] == self.count
    }
    /// The first position whose name is not smaller (or, with `after`, is larger).
    pub fn bound(&self, b: &[u8], id: &Oid, after: bool) -> usize {
        let k = id.0[0] as usize;
        let mut low = if k == 0 { 0 } else { be32(b, self.fanout + 4 * (k - 1)) as usize };
        let mut high = be32(b, self.fanout + 4 * k) as usize;
        let want = &id.0[..self.width];
        while low < high {
            let mid = (low + high) / 2;
            let name = self.get(b, mid);
            if name < want || after && name == want {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        low
    }
    pub fn find(&self, b: &[u8], id: &Oid) -> Option<usize> {
        let at = self.bound(b, id, false);
        (at < self.count && self.get(b, at) == &id.0[..self.width]).then_some(at)
    }
}

struct Index {
    bytes: Vec<u8>,
    kind: OidKind,
    count: usize,
    names: Names,
    /// `None` in the old version 1.
    sums: Option<usize>,
    places: usize,
    step: usize,
    large: usize,
    large_count: usize,
}
impl Index {
    fn open(path: &Path, kind: OidKind) -> Result<Index> {
        let bytes = std::fs::read(path).map_err(io(path))?;
        let wrong = || crate::Error::Damaged(format!("{} is no pack index that git writes", path.display()));
        let h = kind.bytes();
        if bytes.len() < 1032 + 2 * h {
            return Err(wrong());
        }
        let new = bytes[..4] == [0xFF, b't', b'O', b'c'];
        let x = if new {
            if be32(&bytes, 4) != 2 {
                return Err(wrong());
            }
            let count = be32(&bytes, 8 + 255 * 4) as usize;
            let (first, fixed) = (1032, 1032 + count * (h + 8) + 2 * h);
            if bytes.len() < fixed {
                return Err(wrong());
            }
            let names = Names { fanout: 8, first, step: h, width: h, count };
            let places = first + count * (h + 4);
            let large_count = (bytes.len() - fixed) / 8;
            Index {
                kind,
                count,
                names,
                sums: Some(first + count * h),
                places,
                step: 4,
                large: places + 4 * count,
                large_count,
                bytes,
            }
        } else {
            let count = be32(&bytes, 255 * 4) as usize;
            if bytes.len() != 1024 + count * (h + 4) + 2 * h {
                return Err(wrong());
            }
            let names = Names { fanout: 0, first: 1028, step: h + 4, width: h, count };
            Index { kind, count, names, sums: None, places: 1024, step: h + 4, large: 0, large_count: 0, bytes }
        };
        if !x.names.check(&x.bytes) {
            return Err(wrong());
        }
        Ok(x)
    }
    fn name(&self, at: usize) -> Oid {
        Oid::new(self.names.get(&self.bytes, at))
    }
    fn find(&self, id: &Oid) -> Option<usize> {
        self.names.find(&self.bytes, id)
    }
    fn lower(&self, id: &Oid) -> usize {
        self.names.bound(&self.bytes, id, false)
    }
    fn upper(&self, id: &Oid) -> usize {
        self.names.bound(&self.bytes, id, true)
    }
    fn checksum(&self, at: usize) -> Option<u32> {
        self.sums.map(|s| be32(&self.bytes, s + 4 * at))
    }
    /// An impossible place becomes a byte behind the end of every file, which the reader refuses.
    #[inline]
    fn place(&self, at: usize) -> u64 {
        let v = be32(&self.bytes, self.places + at * self.step);
        if self.sums.is_some() && v >> 31 == 1 {
            let k = (v & 0x7FFF_FFFF) as usize;
            return if k < self.large_count { be64(&self.bytes, self.large + 8 * k) } else { u64::MAX };
        }
        v as u64
    }
    /// The `.rev` file is used only when it really is in order. Otherwise the order is made here.
    fn order(&self, rev: &Path) -> Vec<u32> {
        if let Ok(b) = std::fs::read(rev) {
            if b.len() == 12 + 4 * self.count + 2 * self.kind.bytes() && b.starts_with(b"RIDX\0\0\0\x01") {
                let v: Vec<u32> = (0..self.count).map(|k| be32(&b, 12 + 4 * k)).collect();
                let inside = v.iter().all(|&p| (p as usize) < self.count);
                if inside && v.windows(2).all(|w| self.place(w[0] as usize) < self.place(w[1] as usize)) {
                    return v;
                }
            }
        }
        let mut v: Vec<u32> = (0..self.count as u32).collect();
        v.sort_unstable_by_key(|&p| self.place(p as usize));
        v
    }
}
