//! Object names, and the two hash functions that make them.

/// Which hash names the objects of a repository.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum OidKind {
    Sha1,
    Sha256,
}
impl OidKind {
    pub fn bytes(self) -> usize {
        match self {
            OidKind::Sha1 => 20,
            OidKind::Sha256 => 32,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            OidKind::Sha1 => "sha1",
            OidKind::Sha256 => "sha256",
        }
    }
}

/// The name of an object. With SHA-1 the last twelve bytes are zero.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Oid(pub [u8; 32]);

impl Oid {
    pub fn new(bytes: &[u8]) -> Oid {
        let mut a = [0; 32];
        a[..bytes.len()].copy_from_slice(bytes);
        Oid(a)
    }
    pub fn from_hex(s: &str, kind: OidKind) -> Option<Oid> {
        let s = s.as_bytes();
        if s.len() != 2 * kind.bytes() {
            return None;
        }
        let mut a = [0; 32];
        for (k, two) in s.chunks(2).enumerate() {
            a[k] = (digit(two[0])? << 4) | digit(two[1])?;
        }
        Some(Oid(a))
    }
    pub fn hex(&self, kind: OidKind) -> String {
        self.0[..kind.bytes()].iter().map(|b| format!("{b:02x}")).collect()
    }
    /// The first ten letters, enough for a person.
    pub fn short(&self) -> String {
        self.0[..5].iter().map(|b| format!("{b:02x}")).collect()
    }
}
impl std::fmt::Debug for Oid {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.short())
    }
}
pub(crate) fn digit(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

/// The name git gives to an object with this type and content.
pub fn name_of(kind: OidKind, object_type: &str, data: &[u8]) -> Oid {
    let mut all = format!("{object_type} {}\0", data.len()).into_bytes();
    all.extend_from_slice(data);
    match kind {
        OidKind::Sha1 => Oid::new(&sha1(&all)),
        OidKind::Sha256 => Oid::new(&sha256(&all)),
    }
}

fn padded(data: &[u8]) -> Vec<u8> {
    let mut m = data[data.len() / 64 * 64..].to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend_from_slice(&(data.len() as u64 * 8).to_be_bytes());
    m
}

/// FIPS 180-4.
pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h = [0x6745_2301u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    let end = padded(data);
    for block in data.chunks_exact(64).chain(end.chunks_exact(64)) {
        let mut w = [0u32; 80];
        for (k, b) in block.chunks_exact(4).enumerate() {
            w[k] = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for k in 16..80 {
            w[k] = (w[k - 3] ^ w[k - 8] ^ w[k - 14] ^ w[k - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (k, &x) in w.iter().enumerate() {
            let (f, q) = match k / 20 {
                0 => ((b & c) | (!b & d), 0x5A82_7999),
                1 => (b ^ c ^ d, 0x6ED9_EBA1),
                2 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6u32),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(q).wrapping_add(x);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0; 20];
    for (k, x) in h.iter().enumerate() {
        out[4 * k..4 * k + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

#[rustfmt::skip]
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
    0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
    0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
    0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
    0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
    0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// FIPS 180-4.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = [0x6a09e667u32, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let end = padded(data);
    for block in data.chunks_exact(64).chain(end.chunks_exact(64)) {
        let mut w = [0u32; 64];
        for (k, b) in block.chunks_exact(4).enumerate() {
            w[k] = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for k in 16..64 {
            let (x, y) = (w[k - 15], w[k - 2]);
            let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
            let s1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
            w[k] = w[k - 16].wrapping_add(s0).wrapping_add(w[k - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for k in 0..64 {
            let [a, b, c, _, e, f, g, last] = v;
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let t1 = last.wrapping_add(s1).wrapping_add((e & f) ^ (!e & g)).wrapping_add(K[k]).wrapping_add(w[k]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let t2 = s0.wrapping_add((a & b) ^ (a & c) ^ (b & c));
            v = [t1.wrapping_add(t2), a, b, c, v[3].wrapping_add(t1), e, f, g];
        }
        for (x, y) in h.iter_mut().zip(v) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0; 32];
    for (k, x) in h.iter().enumerate() {
        out[4 * k..4 * k + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_names() {
        // The empty blob has these names in every repository in the world.
        assert_eq!(name_of(OidKind::Sha1, "blob", b"").hex(OidKind::Sha1), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
        assert_eq!(
            name_of(OidKind::Sha256, "blob", b"").hex(OidKind::Sha256),
            "473a0f4c3be8a93681a267e3b1e9a7dcda1185436fe141f7749120a303721813"
        );
        assert_eq!(Oid::new(&sha1(b"abc")).hex(OidKind::Sha1), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert!(sha256(b"abc").starts_with(&[0xba, 0x78, 0x16, 0xbf]));
    }
}
