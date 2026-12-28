//! The two checksums git leaves beside its data: CRC-32 (in the pack index, over the packed bytes)
//! and Adler-32 (at the end of each zlib stream, over the unpacked bytes).

const fn tables() -> [[u32; 256]; 16] {
    let mut t = [[0u32; 256]; 16];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut n = 1;
    while n < 16 {
        let mut i = 0;
        while i < 256 {
            t[n][i] = (t[n - 1][i] >> 8) ^ t[0][(t[n - 1][i] & 255) as usize];
            i += 1;
        }
        n += 1;
    }
    t
}
static T: [[u32; 256]; 16] = tables();

/// Sixteen bytes in one step ("slicing by 16").
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    let mut blocks = data.chunks_exact(16);
    for b in &mut blocks {
        let first = c ^ u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let head = first.to_le_bytes();
        c = T[15][head[0] as usize] ^ T[14][head[1] as usize] ^ T[13][head[2] as usize] ^ T[12][head[3] as usize];
        for k in 4..16 {
            c ^= T[15 - k][b[k] as usize];
        }
    }
    for &b in blocks.remainder() {
        c = (c >> 8) ^ T[0][((c ^ b as u32) & 255) as usize];
    }
    !c
}

pub fn adler32(data: &[u8]) -> u32 {
    const M: u32 = 65521;
    let (mut a, mut b) = (1u32, 0u32);
    // After 5552 bytes the sums could leave 32 bits. 5536 is the next smaller multiple of 32.
    for part in data.chunks(5536) {
        let mut blocks = part.chunks_exact(32);
        for x in &mut blocks {
            let (mut sum, mut weighted) = (0u32, 0u32);
            for (k, &v) in x.iter().enumerate() {
                sum += v as u32;
                weighted += (32 - k as u32) * v as u32;
            }
            b += 32 * a + weighted;
            a += sum;
        }
        for &v in blocks.remainder() {
            a += v as u32;
            b += a;
        }
        a %= M;
        b %= M;
    }
    b << 16 | a
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_values() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        let long: Vec<u8> = (0..100_000u32).map(|i| (i * 7 + i / 255) as u8).collect();
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &long {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        assert_eq!(adler32(&long), b << 16 | a);
        assert_eq!(adler32(&vec![255; 200_000]) >> 16, {
            let (mut a, mut b) = (1u64, 0u64);
            for _ in 0..200_000 {
                a = (a + 255) % 65521;
                b = (b + a) % 65521;
            }
            b as u32
        });
        let mut c = !0u32;
        for &x in &long {
            c = (c >> 8) ^ T[0][((c ^ x as u32) & 255) as usize];
        }
        assert_eq!(crc32(&long), !c);
    }
}
