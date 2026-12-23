//! Hexadecimal and base64 (RFC 4648).

/// The alphabet of base64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base64 {
    /// Section 4: `+` and `/`, padded with `=`.
    Standard,
    /// Section 5: `-` and `_`, without padding.
    Url,
}

const HEX: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
];

/// Two lower-case digits for each byte.
pub fn hex(bytes: &[u8]) -> String {
    let digit = |n: u8| HEX.get(usize::from(n & 15)).copied().unwrap_or('0');
    bytes
        .iter()
        .flat_map(|b| [digit(b >> 4), digit(*b)])
        .collect()
}

/// The bytes hexadecimal digits name.
pub fn parse_hex(s: &str) -> Result<Vec<u8>, String> {
    let mut digits = Vec::new();
    for c in s.chars() {
        let d = c
            .to_digit(16)
            .and_then(|d| u8::try_from(d).ok())
            .ok_or("a character is not a hexadecimal digit")?;
        digits.push(d);
    }
    if !digits.len().is_multiple_of(2) {
        return Err("the number of digits is odd".to_string());
    }
    Ok(digits
        .chunks_exact(2)
        .map(|pair| pair.iter().fold(0u8, |n, d| (n << 4) | d))
        .collect())
}

fn symbol(n: u8, kind: Base64) -> char {
    let c = match n & 63 {
        n @ 0..=25 => b'A'.wrapping_add(n),
        n @ 26..=51 => b'a'.wrapping_add(n.wrapping_sub(26)),
        n @ 52..=61 => b'0'.wrapping_add(n.wrapping_sub(52)),
        62 => match kind {
            Base64::Standard => b'+',
            Base64::Url => b'-',
        },
        _ => match kind {
            Base64::Standard => b'/',
            Base64::Url => b'_',
        },
    };
    char::from(c)
}

/// Base64 text of bytes.
pub fn base64(bytes: &[u8], kind: Base64) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let at = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = (at(0) << 16) | (at(1) << 8) | at(2);
        for (i, shift) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(symbol(u8::try_from((n >> shift) & 63).unwrap_or(0), kind));
            } else if kind == Base64::Standard {
                out.push('=');
            }
        }
    }
    out
}

/// The bytes of base64 text. Only the one text [`base64`] writes for some bytes is
/// accepted for them.
pub fn parse_base64(s: &str, kind: Base64) -> Result<Vec<u8>, String> {
    let mut bits = 0u32;
    let mut held = 0u32;
    let mut out = Vec::new();
    let body = match kind {
        Base64::Standard => s.trim_end_matches('='),
        Base64::Url => s,
    };
    for c in body.bytes() {
        let n = (0..64u8)
            .find(|n| symbol(*n, kind) == char::from(c))
            .ok_or("a character is not in the alphabet of base64")?;
        bits = (bits << 6) | u32::from(n);
        held = held.saturating_add(6);
        if held >= 8 {
            held = held.saturating_sub(8);
            out.push(u8::try_from((bits >> held) & 255).unwrap_or(0));
            bits &= (1u32 << held).saturating_sub(1);
        }
    }
    if held >= 6 {
        return Err("the text ends in the middle of a byte".to_string());
    }
    if bits != 0 {
        return Err("a bit that stands for nothing is set".to_string());
    }
    let padding = s.len().saturating_sub(body.len());
    let needed = match kind {
        Base64::Standard => 4usize.saturating_sub(body.len() % 4) % 4,
        Base64::Url => 0,
    };
    if padding != needed {
        return Err("the padding is wrong".to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_vectors_of_rfc_4648() {
        for (plain, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(plain.as_bytes(), Base64::Standard), text);
            assert_eq!(
                parse_base64(text, Base64::Standard).unwrap(),
                plain.as_bytes()
            );
            let url = text.trim_end_matches('=');
            assert_eq!(base64(plain.as_bytes(), Base64::Url), url);
            assert_eq!(parse_base64(url, Base64::Url).unwrap(), plain.as_bytes());
        }
        assert_eq!(base64(&[0xfb, 0xff], Base64::Standard), "+/8=");
        assert_eq!(base64(&[0xfb, 0xff], Base64::Url), "-_8");
    }

    #[test]
    fn only_the_canonical_text_is_accepted() {
        for bad in [
            "Zg", "Zg=", "Zg===", "Zh==", "Z", "Zm9v=", "Zm 9v", "Zm9v\n", "-_8=", "=",
        ] {
            assert!(parse_base64(bad, Base64::Standard).is_err(), "{bad}");
        }
        for bad in ["Zg==", "+/8", "Zh", "Z"] {
            assert!(parse_base64(bad, Base64::Url).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_byte_goes_through_each_encoding() {
        let all: Vec<u8> = (0..=255).collect();
        for n in 0..all.len() {
            let part = &all[n..];
            assert_eq!(parse_hex(&hex(part)).unwrap(), part);
            assert_eq!(parse_hex(&hex(part).to_uppercase()).unwrap(), part);
            for kind in [Base64::Standard, Base64::Url] {
                assert_eq!(parse_base64(&base64(part, kind), kind).unwrap(), part);
            }
        }
        assert!(parse_hex("abc").is_err());
        assert!(parse_hex("0g").is_err());
        assert!(parse_hex("+1").is_err());
    }
}
