//! Squeezes a block for the page (RFC 1951). Every browser can open it again without any script of ours.

const WINDOW: usize = 1 << 15;
const LONGEST: usize = 258;
#[rustfmt::skip]
const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_MORE: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
#[rustfmt::skip]
const DIST_BASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
#[rustfmt::skip]
const DIST_MORE: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

struct Bits {
    out: Vec<u8>,
    bits: u64,
    n: u32,
}
impl Bits {
    fn put(&mut self, v: u32, n: u32) {
        self.bits |= (v as u64) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.bits as u8);
            self.bits >>= 8;
            self.n -= 8;
        }
    }
}

/// Lengths of the best codes with at most `most` bits ("package-merge", Larmore and Hirschberg 1990).
fn lengths(counts: &[u32], most: usize) -> Vec<u8> {
    let mut leaves: Vec<(u64, Vec<u16>)> =
        counts.iter().enumerate().filter(|c| *c.1 > 0).map(|(s, &c)| (c as u64, vec![s as u16])).collect();
    let mut out = vec![0u8; counts.len()];
    if leaves.len() < 2 {
        // One code alone still needs one bit.
        leaves.iter().for_each(|l| out[l.1[0] as usize] = 1);
        return out;
    }
    leaves.sort_by_key(|l| l.0);
    let need = 2 * leaves.len() - 2;
    let mut row = leaves.clone();
    for _ in 1..most {
        let mut next: Vec<(u64, Vec<u16>)> =
            row.chunks_exact(2).map(|p| (p[0].0 + p[1].0, [&p[0].1[..], &p[1].1[..]].concat())).collect();
        next.extend_from_slice(&leaves);
        next.sort_by_key(|l| l.0);
        next.truncate(need);
        row = next;
    }
    row.iter().take(need).flat_map(|l| &l.1).for_each(|&s| out[s as usize] += 1);
    out
}
fn codes(lengths: &[u8]) -> Vec<u32> {
    let mut count = [0u32; 17];
    lengths.iter().for_each(|&l| count[l as usize] += 1);
    count[0] = 0;
    let mut next = [0u32; 17];
    for l in 1..17 {
        next[l] = (next[l - 1] + count[l - 1]) << 1;
    }
    let mut code = |l: u8| {
        if l == 0 {
            return 0;
        }
        let c = next[l as usize];
        next[l as usize] += 1;
        c.reverse_bits() >> (32 - l as u32)
    };
    lengths.iter().map(|&l| code(l)).collect()
}

/// One letter (`dist` 0) or a repeat.
#[derive(Clone, Copy)]
struct Token {
    len: u16,
    dist: u16,
}

fn tokens(d: &[u8]) -> Vec<Token> {
    let mut heads = vec![usize::MAX; 1 << 15];
    let mut chain = vec![usize::MAX; d.len()];
    let hash = |i: usize| (u32::from_le_bytes([d[i], d[i + 1], d[i + 2], 0]).wrapping_mul(0x9E37_79B1) >> 17) as usize;
    let mut out = vec![];
    let mut i = 0;
    while i < d.len() {
        let (mut best, mut dist) = (0, 0);
        if i + 3 <= d.len() {
            let mut at = heads[hash(i)];
            let most = LONGEST.min(d.len() - i);
            for _ in 0..64 {
                if at == usize::MAX || i - at > WINDOW - 1 {
                    break;
                }
                let n = d[at..].iter().zip(&d[i..i + most]).take_while(|(a, b)| a == b).count();
                if n > best {
                    (best, dist) = (n, i - at);
                    if n == most {
                        break;
                    }
                }
                at = chain[at];
            }
        }
        let step = if best >= 3 && !(best == 3 && dist > 4096) { best } else { 1 };
        out.push(if step > 1 {
            Token { len: step as u16, dist: dist as u16 }
        } else {
            Token { len: d[i] as u16, dist: 0 }
        });
        for k in i..(i + step).min(d.len().saturating_sub(2)) {
            let h = hash(k);
            chain[k] = heads[h];
            heads[h] = k;
        }
        i += step;
    }
    out
}

pub fn deflate(d: &[u8]) -> Vec<u8> {
    let list = tokens(d);
    let mut b = Bits { out: Vec::with_capacity(d.len() / 2), bits: 0, n: 0 };
    let parts = list.len().div_ceil(1 << 16).max(1);
    for part in 0..parts {
        let list = &list[part << 16..((part + 1) << 16).min(list.len())];
        let mut letters = [0u32; 286];
        let mut distances = [0u32; 30];
        letters[256] = 1;
        let len_code = |n: u16| LEN_BASE.partition_point(|&b| b <= n) - 1;
        let dist_code = |n: u16| DIST_BASE.partition_point(|&b| b <= n) - 1;
        for t in list {
            if t.dist == 0 {
                letters[t.len as usize] += 1;
            } else {
                letters[257 + len_code(t.len)] += 1;
                distances[dist_code(t.dist)] += 1;
            }
        }
        if distances.iter().all(|&c| c == 0) {
            distances[0] = 1;
        }
        let (l, d) = (lengths(&letters, 15), lengths(&distances, 15));
        let nl = (257..=286).rev().find(|&n| l[n - 1] > 0).unwrap_or(257);
        let nd = (1..=30).rev().find(|&n| d[n - 1] > 0).unwrap_or(1);
        // The lengths themselves, with short signs for repeats.
        let all: Vec<u8> = l[..nl].iter().chain(&d[..nd]).copied().collect();
        let mut runs: Vec<(u8, u32, u32)> = vec![];
        let mut i = 0;
        while i < all.len() {
            let n = all[i..].iter().take_while(|&&x| x == all[i]).count();
            if all[i] == 0 && n >= 3 {
                let n = n.min(138);
                runs.push(if n < 11 { (17, n as u32 - 3, 3) } else { (18, n as u32 - 11, 7) });
                i += n;
            } else {
                runs.push((all[i], 0, 0));
                i += 1;
                let mut more = n - 1;
                while more >= 3 {
                    let n = more.min(6);
                    runs.push((16, n as u32 - 3, 2));
                    more -= n;
                    i += n;
                }
            }
        }
        let mut small = [0u32; 19];
        runs.iter().for_each(|r| small[r.0 as usize] += 1);
        let s = lengths(&small, 7);
        let ns = (4..=19).rev().find(|&n| s[ORDER[n - 1]] > 0).unwrap_or(4);
        let (lc, dc, sc) = (codes(&l), codes(&d), codes(&s));
        b.put((part + 1 == parts) as u32, 1);
        b.put(2, 2);
        b.put(nl as u32 - 257, 5);
        b.put(nd as u32 - 1, 5);
        b.put(ns as u32 - 4, 4);
        ORDER[..ns].iter().for_each(|&k| b.put(s[k] as u32, 3));
        for r in runs {
            b.put(sc[r.0 as usize], s[r.0 as usize] as u32);
            b.put(r.1, r.2);
        }
        for t in list {
            if t.dist == 0 {
                b.put(lc[t.len as usize], l[t.len as usize] as u32);
                continue;
            }
            let k = len_code(t.len);
            b.put(lc[257 + k], l[257 + k] as u32);
            b.put((t.len - LEN_BASE[k]) as u32, LEN_MORE[k] as u32);
            let k = dist_code(t.dist);
            b.put(dc[k], d[k] as u32);
            b.put((t.dist - DIST_BASE[k]) as u32, DIST_MORE[k] as u32);
        }
        b.put(lc[256], l[256] as u32);
    }
    if b.n > 0 {
        b.put(0, 8 - b.n);
    }
    b.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::tests::Dice;
    /// Packed here, opened by the other half of the house.
    #[test]
    fn there_and_back() {
        let mut dice = Dice(7);
        let mut z = grepback_git::inflate::Inflater::default();
        for round in 0..400 {
            let n = [0, 1, 2, 3, 300, 5000, 70_000][round % 7];
            let kinds = [1, 2, 5, 60, 256][dice.to(5)];
            let d: Vec<u8> = (0..n).map(|_| if dice.to(4) == 0 { b'a' } else { dice.to(kinds) as u8 }).collect();
            let mut packed = vec![0x78, 0x9C];
            packed.extend(deflate(&d));
            packed.extend(grepback_git::check::adler32(&d).to_be_bytes());
            let mut out = vec![];
            assert_eq!(z.exact(&packed, &mut out, d.len()), Ok(packed.len()), "round {round}, {n} bytes");
            assert_eq!(out, d);
        }
    }
}
