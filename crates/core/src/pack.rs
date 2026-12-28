//! Small numbers in few bytes. Seven bits in each byte, the eighth says "there is more".

use crate::Error;

pub fn number(to: &mut Vec<u8>, mut v: u64) {
    while v >= 128 {
        to.push(v as u8 | 128);
        v >>= 7;
    }
    to.push(v as u8);
}
/// Small negative numbers stay small, too: 0, -1, 1, -2, 2 ...
pub fn signed(to: &mut Vec<u8>, v: i64) {
    number(to, (v << 1 ^ v >> 63) as u64);
}
pub fn text(to: &mut Vec<u8>, s: &[u8]) {
    number(to, s.len() as u64);
    to.extend_from_slice(s);
}

/// The steps at which a word went up or down. Most of the time by one, and then one number is enough:
/// `gap * 4 + 0` is +1, `gap * 4 + 1` is -1; with `+ 2` and `+ 3` a second number says how many more went up or down.
pub fn hits(to: &mut Vec<u8>, hits: impl Iterator<Item = (u32, i64)>) {
    let mut before = 0;
    for (step, n) in hits {
        let gap = ((step - before) as u64) << 2;
        before = step;
        let (down, size) = ((n < 0) as u64, n.unsigned_abs());
        if size == 1 {
            number(to, gap | down);
        } else {
            number(to, gap | 2 | down);
            number(to, size);
        }
    }
}

/// Reads the numbers back. After an impossible one it stays at the end and says so in [`Take::done`].
pub struct Take<'a> {
    rest: &'a [u8],
    bad: bool,
}
impl<'a> Take<'a> {
    pub fn new(rest: &'a [u8]) -> Self {
        Take { rest, bad: false }
    }
    #[inline]
    pub fn number(&mut self) -> u64 {
        if let Some((&b, rest)) = self.rest.split_first() {
            if b < 128 {
                self.rest = rest;
                return b as u64;
            }
        }
        self.long()
    }
    fn long(&mut self) -> u64 {
        let mut v = 0u64;
        for k in 0..10 {
            let Some(&b) = self.rest.get(k) else { break };
            v |= ((b & 127) as u64) << (7 * k);
            if b < 128 {
                self.rest = &self.rest[k + 1..];
                return v;
            }
        }
        self.bad = true;
        self.rest = &[];
        0
    }
    pub fn small(&mut self) -> u32 {
        let v = self.number();
        u32::try_from(v).unwrap_or_else(|_| {
            self.bad = true;
            0
        })
    }
    pub fn signed(&mut self) -> i64 {
        let v = self.number();
        (v >> 1) as i64 ^ -((v & 1) as i64)
    }
    pub fn bytes(&mut self, n: usize) -> &'a [u8] {
        if n > self.rest.len() {
            self.bad = true;
            self.rest = &[];
            return &[];
        }
        let (a, b) = self.rest.split_at(n);
        self.rest = b;
        a
    }
    pub fn text(&mut self) -> &'a [u8] {
        let n = self.number() as usize;
        self.bytes(n)
    }
    pub fn string(&mut self) -> String {
        String::from_utf8_lossy(self.text()).into_owned()
    }
    /// One hit of the form that [`hits`] writes. `before` is the step of the last one.
    #[inline]
    pub fn hit(&mut self, before: &mut u32) -> (u32, i64) {
        let v = self.number();
        let Some(step) = u32::try_from(v >> 2).ok().and_then(|g| before.checked_add(g)) else {
            self.bad = true;
            return (*before, 0);
        };
        *before = step;
        let size = if v & 2 == 0 { 1 } else { i64::try_from(self.number()).unwrap_or(0) };
        (step, if v & 1 == 1 { -size } else { size })
    }
    pub fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }
    pub fn left(&self) -> usize {
        self.rest.len()
    }
    /// Everything made sense so far.
    pub fn done(&self, what: &str) -> Result<(), Error> {
        if self.bad {
            Err(Error::Damaged(format!("the list of words ({what})")))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let list = [(0, 1), (0, -7), (3, -1), (3, 2), (70_000, 1), (u32::MAX, i64::MAX), (u32::MAX, -i64::MAX)];
        let mut b = vec![];
        hits(&mut b, list.into_iter());
        for v in [0, -1, 1, 63, -64, 64, i64::MAX, i64::MIN] {
            signed(&mut b, v);
        }
        let mut t = Take::new(&b);
        let mut before = 0;
        assert_eq!(list.map(|_| t.hit(&mut before)), list);
        assert_eq!([0; 8].map(|_| t.signed()), [0, -1, 1, 63, -64, 64, i64::MAX, i64::MIN]);
        assert!(t.is_empty() && t.done("").is_ok());
        t.number();
        assert!(t.done("").is_err());
    }
}
