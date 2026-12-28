//! Finds the parts that two whole texts share. Git does not store every version as a difference: after about fifty
//! of them a new chain starts with a whole file. This closes the gap between the end of one chain and the next.
//!
//! It does not have to find the best answer. Whatever it misses is counted on both sides, and the sum stays right.

use grepback_git::delta::Same;

/// Lines of the old text by their hash.
#[derive(Default)]
pub struct Lines {
    table: Vec<(u32, u32)>,
}

fn line_end(t: &[u8], from: usize) -> usize {
    t[from..].iter().position(|&b| b == b'\n').map_or(t.len(), |n| from + n + 1)
}
fn hash(line: &[u8]) -> u32 {
    let mut h = 0x9E37_79B9_7F4A_7C15u64 ^ line.len() as u64;
    for p in line.chunks(8) {
        let mut b = [0; 8];
        b[..p.len()].copy_from_slice(p);
        h = (h ^ u64::from_le_bytes(b)).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        h ^= h >> 32;
    }
    h as u32
}
fn common(a: &[u8], b: &[u8]) -> usize {
    let blocks = a.chunks_exact(32).zip(b.chunks_exact(32)).take_while(|(x, y)| x == y).count() * 32;
    blocks + a[blocks..].iter().zip(&b[blocks..]).take_while(|(x, y)| x == y).count()
}

impl Lines {
    pub fn same(&mut self, old: &[u8], new: &[u8], out: &mut Vec<Same>) {
        out.clear();
        if old.len() >= u32::MAX as usize {
            return;
        }
        // The start is often the same, so the table is only made when it is needed.
        let mut ready = false;
        let (mut i, mut guess) = (0, 0);
        while i < new.len() {
            let end = line_end(new, i);
            let mut n = common(&old[guess..], &new[i..]);
            if i + n < end {
                if !ready {
                    self.fill(old);
                    ready = true;
                }
                match self.find(old, &new[i..end]) {
                    Some(at) => {
                        guess = at;
                        n = common(&old[at..], &new[i..]);
                    }
                    None => {
                        i = end;
                        continue;
                    }
                }
            }
            out.push(Same { old: guess, new: i, len: n });
            // Behind the first difference, at the start of the next line, in both texts.
            i = if i + n == new.len() { i + n } else { line_end(new, i + n) };
            guess = if guess + n == old.len() { guess + n } else { line_end(old, guess + n) };
        }
    }
    fn fill(&mut self, old: &[u8]) {
        let lines = old.iter().filter(|&&b| b == b'\n').count() + 1;
        let size = (lines * 2).next_power_of_two();
        self.table.clear();
        self.table.resize(size, (0, 0));
        let mut at = 0;
        while at < old.len() {
            let end = line_end(old, at);
            let h = hash(&old[at..end]);
            let mut k = h as usize & (size - 1);
            while self.table[k].1 != 0 && self.table[k].0 != h {
                k = (k + 1) & (size - 1);
            }
            // Of equal lines the first one stands for all.
            if self.table[k].1 == 0 {
                self.table[k] = (h, at as u32 + 1);
            }
            at = end;
        }
    }
    fn find(&self, old: &[u8], line: &[u8]) -> Option<usize> {
        let h = hash(line);
        let mut k = h as usize & (self.table.len() - 1);
        while self.table[k].1 != 0 {
            if self.table[k].0 == h {
                let at = self.table[k].1 as usize - 1;
                return old[at..].starts_with(line).then_some(at);
            }
            k = (k + 1) & (self.table.len() - 1);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::{changed, tests::Dice};
    use std::collections::HashMap;
    #[test]
    fn shared_parts_are_the_same_bytes() {
        let mut dice = Dice(8);
        let mut lines = Lines::default();
        for _ in 0..20_000 {
            let mut text = |n: usize| -> Vec<u8> {
                (0..dice.to(n))
                    .flat_map(|_| ["a b\n", "foo\n", "\n", "x_1 = foo\n", "b", "é\n"][dice.to(6)].bytes())
                    .collect()
            };
            let old = text(30);
            let mut new = text(30);
            if new.len() % 3 == 0 {
                new = [&old[..old.len() / 2], &new, &old[old.len() / 2..]].concat();
            }
            let mut same = vec![];
            lines.same(&old, &new, &mut same);
            for s in &same {
                assert_eq!(old[s.old..s.old + s.len], new[s.new..s.new + s.len]);
            }
            assert!(same.windows(2).all(|w| w[0].new + w[0].len <= w[1].new));
            let mut sum: HashMap<Vec<u8>, i32> = HashMap::new();
            changed(&old, &new, &mut same, &mut |w, n| *sum.entry(w.to_vec()).or_default() += n);
            crate::words::all(&old, &mut |w| *sum.entry(w.to_vec()).or_default() += 1);
            crate::words::all(&new, &mut |w| *sum.entry(w.to_vec()).or_default() -= 1);
            assert!(sum.values().all(|n| *n == 0));
        }
    }
}
