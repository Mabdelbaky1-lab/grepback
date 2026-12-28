//! Unpacks one zlib stream (RFC 1950 and 1951) that lies in memory.
//!
//! A pack holds millions of very small streams, most of them below 300 bytes. So the work before the first byte
//! counts more than the speed in the middle: the tables are kept between calls, and a small stream gets small tables.

use crate::{check, damaged, Result};

/// Room behind the text for the longest repeat (258) and the 16-byte steps of the copy loop.
const SPARE: usize = 280;

/// Packed text cannot grow by more than this. Whoever claims more is lying.
pub const MOST: u64 = 1032;

pub fn possible(packed: usize, size: u64) -> bool {
    size <= (packed as u64 + 8) * MOST
}

pub struct Inflater {
    letters: Table,
    distances: Table,
    small: Table,
    fixed: Option<Box<(Table, Table)>>,
}
impl Default for Inflater {
    fn default() -> Self {
        Inflater {
            letters: Table::new(11, letter),
            distances: Table::new(9, distance),
            small: Table::new(7, plain),
            fixed: None,
        }
    }
}

impl Inflater {
    /// Unpacks exactly `size` bytes into `out` and proves them with the checksum at the end.
    /// Gives back how many packed bytes were used.
    pub fn exact(&mut self, packed: &[u8], out: &mut Vec<u8>, size: usize) -> Result<usize> {
        if !possible(packed.len(), size as u64) {
            return damaged("an object claims to be larger than its packed bytes allow");
        }
        let used = self.run(packed, out, size, size)?;
        if out.len() != size {
            return damaged(format!("an object has {} bytes instead of {size}", out.len()));
        }
        Ok(used)
    }

    /// Unpacks a stream of unknown size, but never more than `most` bytes.
    pub fn open(&mut self, packed: &[u8], out: &mut Vec<u8>, most: usize) -> Result<usize> {
        self.run(packed, out, (packed.len() * 4).min(most), most)
    }

    /// Only the first bytes, without any proof. Good for a look at what kind of file it is.
    pub fn peek(&mut self, packed: &[u8], out: &mut Vec<u8>, bytes: usize) {
        out.clear();
        out.resize(bytes + SPARE, 0);
        let mut i = Bits { data: packed.get(2..).unwrap_or(&[]), at: 0, bits: 0, n: 0, pad: 0 };
        let _ = self.blocks(&mut i, out, bytes);
        out.truncate(bytes);
    }

    fn run(&mut self, packed: &[u8], out: &mut Vec<u8>, guess: usize, most: usize) -> Result<usize> {
        if packed.len() < 6 {
            return damaged("a packed object is cut off");
        }
        let head = (packed[0] as u32) << 8 | packed[1] as u32;
        if packed[0] & 15 != 8 || head % 31 != 0 || packed[1] & 32 != 0 {
            return damaged("a packed object does not start like one");
        }
        out.resize(guess + SPARE, 0);
        let mut i = Bits { data: &packed[2..], at: 0, bits: 0, n: 0, pad: 0 };
        let n = self.blocks(&mut i, out, most)?;
        out.truncate(n);
        // Whole bytes that were taken into the register but not used go back.
        let end = 2 + i.at - ((i.n - i.pad) / 8) as usize;
        let Some(sum) = packed.get(end..end + 4) else { return damaged("a packed object is cut off") };
        if u32::from_be_bytes([sum[0], sum[1], sum[2], sum[3]]) != check::adler32(out) {
            return damaged("the checksum of an object is wrong");
        }
        Ok(end + 4)
    }

    fn blocks(&mut self, i: &mut Bits, out: &mut Vec<u8>, most: usize) -> Result<usize> {
        let mut o = 0;
        loop {
            i.fill();
            let last = i.get(1) == 1;
            match i.get(2) {
                0 => o = stored(i, out, o, most)?,
                1 => {
                    let fixed = self.fixed.get_or_insert_with(|| {
                        let mut l = [8u8; 288];
                        l[144..256].fill(9);
                        l[256..280].fill(7);
                        let mut t = (Table::new(9, letter), Table::new(5, distance));
                        let ok = t.0.build(&l, 9).and(t.1.build(&[5; 30], 5));
                        debug_assert!(ok.is_ok());
                        Box::new(t)
                    });
                    o = block(i, out, o, most, &fixed.0, &fixed.1)?;
                }
                2 => {
                    self.read_tables(i)?;
                    o = block(i, out, o, most, &self.letters, &self.distances)?;
                }
                _ => return damaged("a packed object has a part of unknown kind"),
            }
            if i.pad > i.n {
                return damaged("a packed object is cut off");
            }
            if last {
                return Ok(o);
            }
        }
    }

    fn read_tables(&mut self, i: &mut Bits) -> Result<()> {
        const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
        let nl = i.get(5) as usize + 257;
        let nd = i.get(5) as usize + 1;
        let nc = i.get(4) as usize + 4;
        if nl > 286 || nd > 30 {
            return damaged("a table in a packed object is wrong");
        }
        let mut c = [0u8; 19];
        for &k in &ORDER[..nc] {
            i.fill();
            c[k] = i.get(3) as u8;
        }
        self.small.build(&c, 7)?;
        let mut l = [0u8; 320];
        let mut k = 0;
        while k < nl + nd {
            i.fill();
            let s = i.code(&self.small)? >> 16;
            let (v, times) = match s {
                0..=15 => (s as u8, 1),
                16 if k > 0 => (l[k - 1], 3 + i.get(2)),
                17 => (0, 3 + i.get(3)),
                18 => (0, 11 + i.get(7)),
                _ => return damaged("a table in a packed object is wrong"),
            };
            let to = k + times as usize;
            if to > nl + nd {
                return damaged("a table in a packed object is wrong");
            }
            l[k..to].fill(v);
            k = to;
        }
        if l[256] == 0 {
            return damaged("a packed object has no end");
        }
        let left = i.data.len() - i.at.min(i.data.len());
        let (a, b) = if left < 700 { (8, 6) } else { (11, 9) };
        self.letters.build(&l[..nl], a)?;
        self.distances.build(&l[nl..nl + nd], b)
    }
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    bits: u64,
    n: u32,
    /// Bits in the register that do not come from the data. Using one of them means that the end is missing.
    pad: u32,
}
impl Bits<'_> {
    /// At least 56 bits in the register.
    #[inline(always)]
    fn fill(&mut self) {
        if let Some(w) = self.data.get(self.at..self.at + 8) {
            let w = u64::from_le_bytes([w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]]);
            self.bits |= w << self.n;
            self.at += ((63 - self.n) >> 3) as usize;
            self.n |= 56;
        } else {
            self.slowly();
        }
    }
    #[cold]
    #[inline(never)]
    fn slowly(&mut self) {
        // The quick way leaves copies of the next bytes above the counted ones.
        self.bits &= (1u64 << self.n) - 1;
        while self.n <= 55 {
            if let Some(&b) = self.data.get(self.at) {
                self.bits |= (b as u64) << self.n;
                self.at += 1;
            } else {
                self.pad += 8;
            }
            self.n += 8;
        }
    }
    #[inline(always)]
    fn get(&mut self, k: u32) -> u32 {
        let v = self.bits & ((1u64 << k) - 1);
        self.bits >>= k;
        self.n = self.n.wrapping_sub(k);
        v as u32
    }
    #[inline(always)]
    fn code(&mut self, t: &Table) -> Result<u32> {
        let e = t.quick[self.bits as usize & t.mask];
        let k = e & 15;
        if k == 0 {
            return self.long_code(t);
        }
        self.bits >>= k;
        self.n = self.n.wrapping_sub(k);
        Ok(e)
    }
    #[cold]
    #[inline(never)]
    fn long_code(&mut self, t: &Table) -> Result<u32> {
        let (mut code, mut first, mut at) = (0i32, 0i32, 0i32);
        for l in 1..16 {
            code |= self.get(1) as i32;
            let c = t.count[l] as i32;
            if code - c < first {
                return match t.symbols.get((at + code - first) as usize) {
                    Some(&s) => Ok((t.meaning)(s as usize)),
                    None => damaged("a packed object has a code that does not exist"),
                };
            }
            at += c;
            first = (first + c) << 1;
            code <<= 1;
        }
        damaged("a packed object has a code that does not exist")
    }
}

const LENGTH: u32 = 1 << 8;
const END: u32 = 2 << 8;
const BAD: u32 = 3 << 8;
const KIND: u32 = 3 << 8;

#[rustfmt::skip]
const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_MORE: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
#[rustfmt::skip]
const DIST_BASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
#[rustfmt::skip]
const DIST_MORE: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

/// Code length in bits 0..4, extra bits in 4..8, kind in 8..10, value from bit 16 on.
fn letter(s: usize) -> u32 {
    match s {
        0..=255 => (s as u32) << 16,
        256 => END,
        257..=285 => (LEN_BASE[s - 257] as u32) << 16 | LENGTH | (LEN_MORE[s - 257] as u32) << 4,
        _ => BAD,
    }
}
fn distance(s: usize) -> u32 {
    if s < 30 {
        (DIST_BASE[s] as u32) << 16 | (DIST_MORE[s] as u32) << 4
    } else {
        BAD
    }
}
fn plain(s: usize) -> u32 {
    (s as u32) << 16
}

struct Table {
    /// 0: the code is longer than the table is wide.
    quick: Vec<u32>,
    mask: usize,
    count: [u16; 16],
    symbols: [u16; 320],
    meaning: fn(usize) -> u32,
}
impl Table {
    fn new(widest: u32, meaning: fn(usize) -> u32) -> Table {
        Table { quick: vec![0; 1 << widest], mask: 0, count: [0; 16], symbols: [0; 320], meaning }
    }
    fn build(&mut self, lengths: &[u8], width: u32) -> Result<()> {
        let size = 1usize << width;
        self.mask = size - 1;
        let mut count = [0u16; 16];
        for &l in lengths {
            count[(l & 15) as usize] += 1;
        }
        count[0] = 0;
        // More codes than the lengths allow: the table is broken.
        let mut free = 1i32;
        for &c in &count[1..] {
            free = (free << 1) - c as i32;
            if free < 0 {
                return damaged("a table in a packed object is wrong");
            }
        }
        if free > 0 {
            self.quick[..size].fill(0);
        }
        let (mut at, mut code) = ([0u16; 16], [0u32; 16]);
        for l in 1..16 {
            at[l] = at[l - 1] + count[l - 1];
            code[l] = (code[l - 1] + count[l - 1] as u32) << 1;
        }
        for (s, &l) in lengths.iter().enumerate() {
            let l = (l & 15) as usize;
            if l == 0 {
                continue;
            }
            self.symbols[at[l] as usize] = s as u16;
            at[l] += 1;
            let c = code[l];
            code[l] += 1;
            let turned = (c.reverse_bits() >> (32 - l)) as usize;
            if 1 << l <= size {
                let entry = (self.meaning)(s) | l as u32;
                let mut i = turned;
                while i < size {
                    self.quick[i] = entry;
                    i += 1 << l;
                }
            } else {
                self.quick[turned & self.mask] = 0;
            }
        }
        // `symbols` keeps old values behind the used ones. A code never points there, because `count` belongs to this table.
        self.count = count;
        Ok(())
    }
}

#[cold]
#[inline(never)]
fn grow(out: &mut Vec<u8>, o: usize, more: usize, most: usize) -> Result<()> {
    if o + more > most {
        return damaged("an object is larger than it says");
    }
    let n = (out.len() * 2).max(o + more).min(most + SPARE).max(o + more + SPARE);
    out.resize(n, 0);
    Ok(())
}

fn stored(i: &mut Bits, out: &mut Vec<u8>, o: usize, most: usize) -> Result<usize> {
    i.get(i.n % 8);
    let (n, not) = (i.get(16), i.get(16));
    if n != !not & 0xFFFF || i.pad > i.n {
        return damaged("a packed object is wrong");
    }
    let n = n as usize;
    i.at -= ((i.n - i.pad) / 8) as usize;
    (i.bits, i.n, i.pad) = (0, 0, 0);
    let Some(from) = i.data.get(i.at..i.at + n) else { return damaged("a packed object is cut off") };
    if o + n > most {
        return damaged("an object is larger than it says");
    }
    if o + n + SPARE > out.len() {
        grow(out, o, n, most)?;
    }
    out[o..o + n].copy_from_slice(from);
    i.at += n;
    Ok(o + n)
}

fn block(
    i: &mut Bits,
    all: &mut Vec<u8>,
    mut o: usize,
    most: usize,
    letters: &Table,
    distances: &Table,
) -> Result<usize> {
    loop {
        if o + SPARE > all.len() {
            if o > most {
                return damaged("an object is larger than it says");
            }
            grow(all, o, 0, most)?;
        }
        if i.pad > i.n {
            return damaged("a packed object is cut off");
        }
        i.fill();
        let buf = &mut all[..];
        let mut e = i.code(letters)?;
        // Up to three letters fit into one filling of the register (3 x 15 bits) next to the length code.
        if e & KIND == 0 {
            buf[o] = (e >> 16) as u8;
            o += 1;
            e = i.code(letters)?;
            if e & KIND == 0 {
                buf[o] = (e >> 16) as u8;
                o += 1;
                e = i.code(letters)?;
                if e & KIND == 0 {
                    buf[o] = (e >> 16) as u8;
                    o += 1;
                    continue;
                }
            }
        }
        if e & KIND != LENGTH {
            if o > most {
                return damaged("an object is larger than it says");
            }
            return if e & KIND == END { Ok(o) } else { damaged("a packed object has a code that does not exist") };
        }
        let n = (e >> 16) as usize + i.get(e >> 4 & 15) as usize;
        i.fill();
        let d = i.code(distances)?;
        if d & KIND == BAD {
            return damaged("a packed object has a code that does not exist");
        }
        let back = (d >> 16) as usize + i.get(d >> 4 & 15) as usize;
        if back > o {
            return damaged("a packed object repeats text from before its start");
        }
        let from = o - back;
        if back >= 16 {
            let (old, new) = buf.split_at_mut(o);
            if from + n + 16 <= o {
                for (a, b) in new[..n + 15].chunks_exact_mut(16).zip(old[from..from + n + 15].chunks_exact(16)) {
                    a.copy_from_slice(b);
                }
            } else {
                let mut k = 0;
                while k < n {
                    let m = back.min(n - k);
                    buf.copy_within(from + k..from + k + m, o + k);
                    k += m;
                }
            }
        } else if back == 1 {
            let x = buf[from];
            buf[o..o + n].fill(x);
        } else {
            for k in 0..n {
                buf[o + k] = buf[from + k];
            }
        }
        o += n;
    }
}
