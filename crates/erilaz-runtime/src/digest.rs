//! SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104), tested against published vectors.
//! There is no branch and no index here that depends on the data.

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const START: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

const BLOCK: usize = 64;

fn compress(state: &mut [u32; 8], block: &[u8]) {
    let mut words: Vec<u32> = block
        .chunks_exact(4)
        .map(|c| c.iter().fold(0u32, |n, b| (n << 8) | u32::from(*b)))
        .collect();
    let at = |words: &[u32], i: usize| words.get(i).copied().unwrap_or(0);
    for i in 16..BLOCK {
        let a = at(&words, i.saturating_sub(15));
        let b = at(&words, i.saturating_sub(2));
        let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
        let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
        words.push(
            at(&words, i.saturating_sub(16))
                .wrapping_add(s0)
                .wrapping_add(at(&words, i.saturating_sub(7)))
                .wrapping_add(s1),
        );
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (k, w) in K.iter().zip(&words) {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let choice = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(choice)
            .wrapping_add(*k)
            .wrapping_add(*w);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let majority = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(majority);
        (h, g, f, e) = (g, f, e, d.wrapping_add(t1));
        (d, c, b, a) = (c, b, a, t1.wrapping_add(t2));
    }
    for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *s = s.wrapping_add(v);
    }
}

/// The SHA-256 digest of bytes in several parts, as if they were one.
fn sha256_parts(parts: &[&[u8]]) -> Vec<u8> {
    let mut state = START;
    let mut rest: Vec<u8> = Vec::new();
    let mut length = 0u64;
    for part in parts {
        length = length.wrapping_add(u64::try_from(part.len()).unwrap_or(u64::MAX));
        let mut part = *part;
        if !rest.is_empty() {
            let (head, tail) = part.split_at(BLOCK.saturating_sub(rest.len()).min(part.len()));
            rest.extend_from_slice(head);
            part = tail;
            if rest.len() == BLOCK {
                compress(&mut state, &rest);
                rest.clear();
            }
        }
        let mut blocks = part.chunks_exact(BLOCK);
        for block in &mut blocks {
            compress(&mut state, block);
        }
        rest.extend_from_slice(blocks.remainder());
    }
    rest.push(0x80);
    while rest.len() % BLOCK != 56 {
        rest.push(0);
    }
    rest.extend_from_slice(&length.wrapping_mul(8).to_be_bytes());
    for block in rest.chunks_exact(BLOCK) {
        compress(&mut state, block);
    }
    state.iter().flat_map(|w| w.to_be_bytes()).collect()
}

/// The SHA-256 digest of `data`: 32 bytes.
pub fn sha256(data: &[u8]) -> Vec<u8> {
    sha256_parts(&[data])
}

/// HMAC-SHA-256 of `data` under `key`: 32 bytes.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut block = if key.len() > BLOCK {
        sha256(key)
    } else {
        key.to_vec()
    };
    block.resize(BLOCK, 0);
    let pad = |with: u8| -> Vec<u8> { block.iter().map(|b| b ^ with).collect() };
    let inner = sha256_parts(&[&pad(0x36), data]);
    sha256_parts(&[&pad(0x5c), &inner])
}

/// Are the bytes the same? Every byte of both is read, whatever is found.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    let longest = a.len().max(b.len());
    let mut differ = u8::from(a.len() != b.len());
    for i in 0..longest {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        differ |= x ^ y;
    }
    std::hint::black_box(differ) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::{hex, parse_hex};

    #[test]
    fn sha256_matches_the_vectors_of_nist() {
        // The examples of FIPS 180-4, and the empty message and the million of NIST's
        // Secure Hash Standard validation set.
        for (text, want) in [
            (
                String::new(),
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                "abc".to_string(),
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq".to_string(),
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
            (
                "a".repeat(1_000_000),
                "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
            ),
        ] {
            assert_eq!(hex(&sha256(text.as_bytes())), want);
        }
    }

    #[test]
    fn the_padding_is_right_at_every_length_around_a_block() {
        // One message in one part, and cut in two at every place, is one digest.
        let data: Vec<u8> = (0..200u8).collect();
        for n in 0..data.len() {
            let whole = sha256(&data[..n]);
            for cut in 0..=n {
                assert_eq!(sha256_parts(&[&data[..cut], &data[cut..n]]), whole);
            }
        }
    }

    #[test]
    fn hmac_matches_the_vectors_of_rfc_4231() {
        let b = |h: &str| parse_hex(h).unwrap();
        for (key, data, want) in [
            (
                vec![0x0b; 20],
                b"Hi There".to_vec(),
                "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
            ),
            (
                b"Jefe".to_vec(),
                b"what do ya want for nothing?".to_vec(),
                "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
            ),
            (
                vec![0xaa; 20],
                vec![0xdd; 50],
                "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe",
            ),
            (
                b("0102030405060708090a0b0c0d0e0f10111213141516171819"),
                vec![0xcd; 50],
                "82558a389a443c0ea4cc819899f2083a85f0faa3e578f8077a2e3ff46729665b",
            ),
            (
                vec![0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First".to_vec(),
                "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54",
            ),
        ] {
            assert_eq!(hex(&hmac_sha256(&key, &data)), want);
        }
    }

    #[test]
    fn same_compares_length_and_content() {
        assert!(same(b"", b""));
        assert!(same(b"abc", b"abc"));
        assert!(!same(b"abc", b"abd"));
        assert!(!same(b"abc", b"abc\0"));
    }
}
