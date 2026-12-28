//! The difference between two objects as git stores it: "copy these bytes of the other object" and "insert those".

use crate::{damaged, Result};

/// `len` bytes that are the same at `old` in the base and at `new` in the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Same {
    pub old: usize,
    pub new: usize,
    pub len: usize,
}

fn number(d: &mut &[u8]) -> Result<u64> {
    let (mut v, mut shift) = (0u64, 0);
    loop {
        let Some((&b, rest)) = d.split_first() else { return damaged("a stored difference is cut off") };
        *d = rest;
        if shift > 56 {
            return damaged("a stored difference has an impossible size");
        }
        v |= ((b & 127) as u64) << shift;
        if b < 128 {
            return Ok(v);
        }
        shift += 7;
    }
}

/// The size of the base and of the result. They stand in the first bytes.
pub fn sizes(mut delta: &[u8]) -> Result<(u64, u64)> {
    Ok((number(&mut delta)?, number(&mut delta)?))
}

/// Builds the new object. `same` receives what was copied, neighbours joined together.
pub fn apply(base: &[u8], mut d: &[u8], out: &mut Vec<u8>, same: &mut Vec<Same>) -> Result<()> {
    same.clear();
    out.clear();
    let (from, to) = (number(&mut d)?, number(&mut d)?);
    if from != base.len() as u64 {
        return damaged("a stored difference belongs to another object");
    }
    // Each copy command has at least two bytes and gives at most 16 MB: a wild claim is found before memory is asked for.
    if to > (d.len() as u64).saturating_mul(0xFF_FFFF) {
        return damaged("a stored difference has an impossible size");
    }
    let to = to as usize;
    out.reserve(to.min(1 << 26));
    while let Some((&op, rest)) = d.split_first() {
        d = rest;
        if op & 128 != 0 {
            let (mut at, mut len) = (0usize, 0usize);
            for k in 0..7 {
                if op >> k & 1 == 1 {
                    let Some((&b, rest)) = d.split_first() else { return damaged("a stored difference is cut off") };
                    d = rest;
                    if k < 4 {
                        at |= (b as usize) << (8 * k);
                    } else {
                        len |= (b as usize) << (8 * (k - 4));
                    }
                }
            }
            if len == 0 {
                len = 0x10000;
            }
            let Some(part) = base.get(at..at + len) else {
                return damaged("a stored difference copies more than there is");
            };
            match same.last_mut() {
                Some(l) if l.old + l.len == at && l.new + l.len == out.len() => l.len += len,
                _ => same.push(Same { old: at, new: out.len(), len }),
            }
            out.extend_from_slice(part);
        } else if op > 0 {
            let Some(part) = d.get(..op as usize) else { return damaged("a stored difference is cut off") };
            out.extend_from_slice(part);
            d = &d[op as usize..];
        } else {
            return damaged("a stored difference has a command that git does not use");
        }
        if out.len() > to {
            return damaged("a stored difference gives more than it says");
        }
    }
    if out.len() != to {
        return damaged("a stored difference gives less than it says");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copies_and_insertions() {
        // From "hello world" to "hello big world": copy 0..6, insert "big ", copy 6..11.
        let d = [11, 15, 0x90, 6, 4, b'b', b'i', b'g', b' ', 0x91, 6, 5];
        let (mut out, mut same) = (vec![], vec![]);
        apply(b"hello world", &d, &mut out, &mut same).unwrap();
        assert_eq!(out, b"hello big world");
        assert_eq!(same, [Same { old: 0, new: 0, len: 6 }, Same { old: 6, new: 10, len: 5 }]);
        for cut in 0..d.len() {
            assert!(apply(b"hello world", &d[..cut], &mut out, &mut same).is_err());
        }
        assert!(apply(b"hello", &d, &mut out, &mut same).is_err());
    }
}
