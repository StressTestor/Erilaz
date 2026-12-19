//! The one data table of the alphabet.
//!
//! This file is the only place in the implementation where a rune glyph is written
//! down. Every other part of Erilaz asks this table: the lexer for membership and the
//! keyword set, the formatter for the rune and alias spellings, the tools for the key
//! map. A keyword must never be written as a glyph anywhere else.
//!
//! The table is normative: `SPEC.md` section 3 is tested against it.

/// A keyword. Each is exactly one Elder rune and has exactly one ASCII alias.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Keyword {
    Fn,
    Mut,
    Enum,
    Loop,
    Continue,
    Return,
    False,
    If,
    True,
    Break,
    Else,
    Match,
    Let,
    In,
    Struct,
}

impl Keyword {
    /// Every keyword, in the order of the table.
    pub const ALL: [Keyword; 15] = [
        Keyword::Fn,
        Keyword::Mut,
        Keyword::Enum,
        Keyword::Loop,
        Keyword::Continue,
        Keyword::Return,
        Keyword::False,
        Keyword::If,
        Keyword::True,
        Keyword::Break,
        Keyword::Else,
        Keyword::Match,
        Keyword::Let,
        Keyword::In,
        Keyword::Struct,
    ];

    /// The keyword spelled in ASCII: the name of its rune. This is a reserved word.
    pub fn alias(self) -> &'static str {
        self.entry().alias
    }

    /// The English word for what the keyword does. Only for prose and diagnostics:
    /// a program never spells a keyword this way.
    pub fn name(self) -> &'static str {
        match self {
            Keyword::Fn => "fn",
            Keyword::Mut => "mut",
            Keyword::Enum => "enum",
            Keyword::Loop => "loop",
            Keyword::Continue => "continue",
            Keyword::Return => "return",
            Keyword::False => "false",
            Keyword::If => "if",
            Keyword::True => "true",
            Keyword::Break => "break",
            Keyword::Else => "else",
            Keyword::Match => "match",
            Keyword::Let => "let",
            Keyword::In => "in",
            Keyword::Struct => "struct",
        }
    }

    /// The table row of the keyword.
    pub fn entry(self) -> &'static Rune {
        ELDER
            .iter()
            .find(|entry| entry.kw == Some(self))
            .unwrap_or(&ELDER[0])
    }

    /// The keyword's rune. The table gives every keyword exactly one rune (tested).
    pub fn rune(self) -> char {
        for entry in ELDER {
            if entry.kw == Some(self) {
                return entry.ch;
            }
        }
        '\u{FFFD}'
    }

    /// The spelling used by tools and the REPL.
    pub fn text(self, style: Style) -> String {
        match style {
            Style::Rune => self.rune().to_string(),
            Style::Ascii => self.alias().to_string(),
        }
    }

    /// The keyword spelled by an ASCII alias, if that alias is bound to one.
    pub fn from_alias(alias: &str) -> Option<Keyword> {
        elder_by_alias(alias).and_then(|entry| entry.kw)
    }

    /// The keyword of a rune, if that rune is bound to one.
    pub fn from_rune(c: char) -> Option<Keyword> {
        elder(c).and_then(|entry| entry.kw)
    }
}

/// One row of the Elder Futhark table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rune {
    /// The glyph.
    pub ch: char,
    /// Its Unicode name, lowercased. A reserved word, whether or not it is a keyword.
    pub alias: &'static str,
    /// Its key in the `\` escape.
    pub key: char,
    /// The keyword bound to it, if any. The other nine aliases are reserved.
    pub kw: Option<Keyword>,
}

/// Elder Futhark: identifiers and keywords. Normative.
pub const ELDER: [Rune; 24] = [
    Rune {
        ch: 'ᚠ',
        alias: "fehu",
        key: 'f',
        kw: Some(Keyword::Fn),
    },
    Rune {
        ch: 'ᚢ',
        alias: "uruz",
        key: 'u',
        kw: Some(Keyword::Mut),
    },
    Rune {
        ch: 'ᚦ',
        alias: "thurisaz",
        key: 'x',
        kw: None,
    },
    Rune {
        ch: 'ᚨ',
        alias: "ansuz",
        key: 'a',
        kw: Some(Keyword::Enum),
    },
    Rune {
        ch: 'ᚱ',
        alias: "raido",
        key: 'r',
        kw: Some(Keyword::Loop),
    },
    Rune {
        ch: 'ᚲ',
        alias: "kauna",
        key: 'k',
        kw: Some(Keyword::Continue),
    },
    Rune {
        ch: 'ᚷ',
        alias: "gebo",
        key: 'g',
        kw: Some(Keyword::Return),
    },
    Rune {
        ch: 'ᚹ',
        alias: "wunjo",
        key: 'w',
        kw: None,
    },
    Rune {
        ch: 'ᚺ',
        alias: "haglaz",
        key: 'h',
        kw: None,
    },
    Rune {
        ch: 'ᚾ',
        alias: "naudiz",
        key: 'n',
        kw: Some(Keyword::False),
    },
    Rune {
        ch: 'ᛁ',
        alias: "isaz",
        key: 'i',
        kw: Some(Keyword::If),
    },
    Rune {
        ch: 'ᛃ',
        alias: "jeran",
        key: 'j',
        kw: None,
    },
    Rune {
        ch: 'ᛇ',
        alias: "iwaz",
        key: 'y',
        kw: None,
    },
    Rune {
        ch: 'ᛈ',
        alias: "pertho",
        key: 'p',
        kw: None,
    },
    Rune {
        ch: 'ᛉ',
        alias: "algiz",
        key: 'z',
        kw: None,
    },
    Rune {
        ch: 'ᛊ',
        alias: "sowilo",
        key: 's',
        kw: Some(Keyword::Struct),
    },
    Rune {
        ch: 'ᛏ',
        alias: "tiwaz",
        key: 't',
        kw: Some(Keyword::True),
    },
    Rune {
        ch: 'ᛒ',
        alias: "berkanan",
        key: 'b',
        kw: Some(Keyword::Break),
    },
    Rune {
        ch: 'ᛖ',
        alias: "ehwaz",
        key: 'e',
        kw: Some(Keyword::Else),
    },
    Rune {
        ch: 'ᛗ',
        alias: "mannaz",
        key: 'm',
        kw: Some(Keyword::Match),
    },
    Rune {
        ch: 'ᛚ',
        alias: "laukaz",
        key: 'l',
        kw: Some(Keyword::Let),
    },
    Rune {
        ch: 'ᛜ',
        alias: "ingwaz",
        key: 'q',
        kw: Some(Keyword::In),
    },
    Rune {
        ch: 'ᛞ',
        alias: "dagaz",
        key: 'd',
        kw: None,
    },
    Rune {
        ch: 'ᛟ',
        alias: "othalan",
        key: 'o',
        kw: None,
    },
];

/// Younger Futhark, long-branch forms: the digits of `0y` literals, in order 0 to F.
///
/// This mapping is a design convention of Erilaz. It is not a historical fact about the
/// Younger Futhark, and it is not an instruction encoding: Erilaz has no bytecode.
pub const YOUNGER: [char; 16] = [
    'ᚠ', 'ᚢ', 'ᚦ', 'ᚬ', 'ᚱ', 'ᚴ', 'ᚼ', 'ᚾ', 'ᛁ', 'ᛅ', 'ᛋ', 'ᛏ', 'ᛒ', 'ᛘ', 'ᛚ', 'ᛦ',
];

/// The first and last codepoint of the Unicode Runic block.
const RUNIC_FIRST: char = '\u{16A0}';
const RUNIC_LAST: char = '\u{16FF}';

/// Runic punctuation, reserved and unused in v0.
const PUNCT_FIRST: char = '\u{16EB}';
const PUNCT_LAST: char = '\u{16ED}';

/// Every escape key, in table order, for diagnostics.
pub const ESCAPE_KEYS: &str = "f u x a r k g w h n i j y p z s t b e m l q d o";

/// Is this codepoint in the Unicode Runic block?
pub fn is_runic(c: char) -> bool {
    (RUNIC_FIRST..=RUNIC_LAST).contains(&c)
}

/// Is this one of the three reserved runic punctuation marks?
pub fn is_runic_punctuation(c: char) -> bool {
    (PUNCT_FIRST..=PUNCT_LAST).contains(&c)
}

/// The table row of an Elder rune.
pub fn elder(c: char) -> Option<&'static Rune> {
    ELDER.iter().find(|entry| entry.ch == c)
}

/// The table row of an ASCII alias (exact match, lower case).
pub fn elder_by_alias(alias: &str) -> Option<&'static Rune> {
    ELDER.iter().find(|entry| entry.alias == alias)
}

/// Is this codepoint one of the 24?
pub fn is_elder(c: char) -> bool {
    elder(c).is_some()
}

/// The digit value of a Younger rune, 0 to 15.
pub fn younger_value(c: char) -> Option<u8> {
    YOUNGER
        .iter()
        .position(|&y| y == c)
        .map(|i| u8::try_from(i).unwrap_or(u8::MAX))
}

/// The rune of an escape key.
pub fn key_rune(key: char) -> Option<char> {
    ELDER
        .iter()
        .find(|entry| entry.key == key)
        .map(|entry| entry.ch)
}

/// The escape key of an Elder rune.
pub fn rune_key(c: char) -> Option<char> {
    elder(c).map(|entry| entry.key)
}

/// Is this a character that may follow the first rune of an identifier: a digit or `_`?
fn is_tail(c: char) -> bool {
    c.is_ascii_digit() || c == '_'
}

/// Is this a well-formed identifier: one or more Elder runes, then digits and `_`.
pub fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if is_elder(first) => {}
        _ => return false,
    }
    chars.all(|c| is_elder(c) || is_tail(c))
}

/// The rune spelling of an identifier typed in ASCII: `fib` gives the runes of `\fib`.
/// `None` when a letter is not an escape key, or a digit or `_` comes first.
pub fn keys_to_runes(keys: &str) -> Option<String> {
    let mut out = String::new();
    for (i, c) in keys.chars().enumerate() {
        if i == 0 {
            out.push(key_rune(c)?);
        } else if is_tail(c) {
            out.push(c);
        } else {
            out.push(key_rune(c)?);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The escape keys of a rune identifier, without the leading backslash.
/// `None` when the name is not a well-formed identifier.
pub fn runes_to_keys(name: &str) -> Option<String> {
    is_identifier(name).then(|| name.chars().map(|c| rune_key(c).unwrap_or(c)).collect())
}

/// How names and keywords are spelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// The canonical form.
    Rune,
    /// The keyboard form: aliases, and `\` escapes.
    Ascii,
}

/// An identifier in the given style. A name that is not well formed is shown as it is.
pub fn ident_text(name: &str, style: Style) -> String {
    match style {
        Style::Rune => name.to_string(),
        Style::Ascii => match runes_to_keys(name) {
            Some(keys) => format!("\\{keys}"),
            None => name.to_string(),
        },
    }
}

/// An identifier for a diagnostic: both spellings when they differ, as `ᚠᛁᛒ` (`\fib`).
pub fn ident_both(name: &str) -> String {
    match runes_to_keys(name) {
        Some(keys) => format!("`{name}` (`\\{keys}`)"),
        None => format!("`{name}`"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(keys: &str) -> String {
        keys_to_runes(keys).unwrap_or_default()
    }

    #[test]
    fn table_has_24_distinct_runes_keys_and_aliases() {
        for (i, a) in ELDER.iter().enumerate() {
            for (j, b) in ELDER.iter().enumerate() {
                if i != j {
                    assert_ne!(a.ch, b.ch);
                    assert_ne!(a.key, b.key);
                    assert_ne!(a.alias, b.alias);
                }
            }
            assert!(is_runic(a.ch));
            assert!(is_elder(a.ch));
            assert_eq!(rune_key(a.ch), Some(a.key));
            assert_eq!(key_rune(a.key), Some(a.ch));
            assert_eq!(elder_by_alias(a.alias), Some(a));
        }
    }

    #[test]
    fn each_rune_is_the_one_spec_md_names_by_code_point() {
        // The table of SPEC.md section 3, by its column of code points: the rune, the
        // alias and the escape key of each row. A glyph that looks like another one in
        // a font is no evidence; the code point is.
        let spec: [(char, &str, char); 24] = [
            ('\u{16A0}', "fehu", 'f'),
            ('\u{16A2}', "uruz", 'u'),
            ('\u{16A6}', "thurisaz", 'x'),
            ('\u{16A8}', "ansuz", 'a'),
            ('\u{16B1}', "raido", 'r'),
            ('\u{16B2}', "kauna", 'k'),
            ('\u{16B7}', "gebo", 'g'),
            ('\u{16B9}', "wunjo", 'w'),
            ('\u{16BA}', "haglaz", 'h'),
            ('\u{16BE}', "naudiz", 'n'),
            ('\u{16C1}', "isaz", 'i'),
            ('\u{16C3}', "jeran", 'j'),
            ('\u{16C7}', "iwaz", 'y'),
            ('\u{16C8}', "pertho", 'p'),
            ('\u{16C9}', "algiz", 'z'),
            ('\u{16CA}', "sowilo", 's'),
            ('\u{16CF}', "tiwaz", 't'),
            ('\u{16D2}', "berkanan", 'b'),
            ('\u{16D6}', "ehwaz", 'e'),
            ('\u{16D7}', "mannaz", 'm'),
            ('\u{16DA}', "laukaz", 'l'),
            ('\u{16DC}', "ingwaz", 'q'),
            ('\u{16DE}', "dagaz", 'd'),
            ('\u{16DF}', "othalan", 'o'),
        ];
        for (ch, alias, key) in spec {
            assert_eq!(key_rune(key), Some(ch), "the rune of key {key:?}");
            assert_eq!(rune_key(ch), Some(key), "the key of {alias}");
            let entry = elder_by_alias(alias).unwrap_or_else(|| panic!("no rune is {alias}"));
            assert_eq!(entry.ch, ch, "the rune of {alias}");
        }
        // the sixteen digit runes, by value
        let digits: [char; 16] = [
            '\u{16A0}', '\u{16A2}', '\u{16A6}', '\u{16AC}', '\u{16B1}', '\u{16B4}', '\u{16BC}',
            '\u{16BE}', '\u{16C1}', '\u{16C5}', '\u{16CB}', '\u{16CF}', '\u{16D2}', '\u{16D8}',
            '\u{16DA}', '\u{16E6}',
        ];
        for (value, ch) in digits.into_iter().enumerate() {
            assert_eq!(younger_value(ch), Some(value as u8), "the digit {ch}");
        }
    }

    #[test]
    fn every_keyword_has_exactly_one_rune_and_alias() {
        for kw in Keyword::ALL {
            let runes: Vec<char> = ELDER
                .iter()
                .filter(|e| e.kw == Some(kw))
                .map(|e| e.ch)
                .collect();
            assert_eq!(runes.len(), 1);
            assert_eq!(kw.rune(), runes[0]);
            assert_eq!(Keyword::from_alias(kw.alias()), Some(kw));
        }
        let bound: Vec<Keyword> = ELDER.iter().filter_map(|e| e.kw).collect();
        assert_eq!(bound.len(), Keyword::ALL.len());
    }

    #[test]
    fn the_owner_examples_hold() {
        // The owner's working examples: `gebo` / ᚷ for return, `raido` / ᚱ for loop.
        assert_eq!(Keyword::Return.alias(), "gebo");
        assert_eq!(Keyword::Return.rune(), key_rune('g').unwrap());
        assert_eq!(Keyword::Loop.alias(), "raido");
        assert_eq!(Keyword::Loop.rune(), key_rune('r').unwrap());
        assert_eq!(Keyword::Return.name(), "return");
        assert_eq!(
            Keyword::from_rune(key_rune('g').unwrap()),
            Some(Keyword::Return)
        );
        assert_eq!(Keyword::from_alias("thurisaz"), None);
        assert_eq!(Keyword::Let.alias(), "laukaz");
        assert_eq!(
            r("fib"),
            format!(
                "{}{}{}",
                key_rune('f').unwrap(),
                key_rune('i').unwrap(),
                key_rune('b').unwrap()
            )
        );
        assert_eq!(runes_to_keys(&r("fib")).as_deref(), Some("fib"));
        assert_eq!(keys_to_runes("c"), None);
        assert_eq!(keys_to_runes("v"), None);
        assert_eq!(keys_to_runes(""), None);
        assert_eq!(
            keys_to_runes("a1_b2"),
            Some(format!(
                "{}1_{}2",
                key_rune('a').unwrap(),
                key_rune('b').unwrap()
            ))
        );
        assert_eq!(keys_to_runes("1a"), None);
        assert_eq!(runes_to_keys(&r("fib")), Some("fib".to_string()));
    }

    #[test]
    fn younger_digits_are_a_complete_nibble() {
        let mut seen = std::collections::HashSet::new();
        (0u8..16).for_each(|v| {
            let c = YOUNGER.get(usize::from(v)).copied().unwrap_or(' ');
            assert!(seen.insert(c));
            assert_eq!(younger_value(c), Some(v));
        });
    }

    #[test]
    fn style_text() {
        let fib = r("fib");
        assert_eq!(ident_text(&fib, Style::Rune), fib);
        assert_eq!(ident_text(&fib, Style::Ascii), "\\fib");
        assert_eq!(Keyword::Return.text(Style::Ascii), "gebo");
        assert_eq!(
            Keyword::Return.text(Style::Rune),
            key_rune('g').unwrap().to_string()
        );
        assert_eq!(ident_both(&fib), format!("`{fib}` (`\\fib`)"));
    }
}
