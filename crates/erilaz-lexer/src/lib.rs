#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
        clippy::indexing_slicing,
        clippy::arithmetic_side_effects,
        clippy::string_slice
    )
)]
//! The lexer. It turns bytes into tokens, or into one diagnostic.
//!
//! Every rule is in `SPEC.md` section 2. The lexer never panics: arbitrary bytes give
//! E0001 or another diagnostic. Comments are kept as trivia on the token that follows
//! them, so the formatter can print them back byte for byte.

use std::sync::Arc;

use erilaz_core::diag::{Code, Diagnostic, char_name, char_quoted, is_bidi_control, is_hidden};
use erilaz_core::runes::{self, Keyword, is_runic, is_runic_punctuation};
use erilaz_core::{Span, limits};

/// What kind of token this is.
#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    /// A keyword, spelled as its rune or as its alias.
    Keyword(Keyword),
    /// An identifier, always in its rune spelling.
    Ident(Arc<str>),
    /// An integer literal.
    Int(i64),
    /// A float literal.
    Float(f64),
    /// A string literal, decoded.
    Str(Arc<str>),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Semi,
    Colon,
    Arrow,
    FatArrow,
    Assign,
    Dot,
    Underscore,
    Pipe,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    AndAnd,
    OrOr,
    Bang,
    /// The end of the input. It carries the comments after the last token.
    Eof,
}

impl TokenKind {
    /// How a parser's message names it.
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Keyword(kw) => format!("keyword `{}` ({})", kw.alias(), kw.rune()),
            TokenKind::Ident(name) => format!("identifier `{name}`"),
            TokenKind::Int(_) => "integer literal".to_string(),
            TokenKind::Float(_) => "float literal".to_string(),
            TokenKind::Str(_) => "string literal".to_string(),
            TokenKind::Eof => "end of input".to_string(),
            other => format!("`{}`", other.text()),
        }
    }

    /// The punctuation text of a token. Words and literals answer with a placeholder.
    pub fn text(&self) -> &'static str {
        match self {
            TokenKind::LParen => "(",
            TokenKind::RParen => ")",
            TokenKind::LBrace => "{",
            TokenKind::RBrace => "}",
            TokenKind::LBracket => "[",
            TokenKind::RBracket => "]",
            TokenKind::Comma => ",",
            TokenKind::Semi => ";",
            TokenKind::Colon => ":",
            TokenKind::Arrow => "->",
            TokenKind::FatArrow => "=>",
            TokenKind::Assign => "=",
            TokenKind::Dot => ".",
            TokenKind::Underscore => "_",
            TokenKind::Pipe => "|",
            TokenKind::EqEq => "==",
            TokenKind::NotEq => "!=",
            TokenKind::Lt => "<",
            TokenKind::Le => "<=",
            TokenKind::Gt => ">",
            TokenKind::Ge => ">=",
            TokenKind::Plus => "+",
            TokenKind::Minus => "-",
            TokenKind::Star => "*",
            TokenKind::Slash => "/",
            TokenKind::Percent => "%",
            TokenKind::AndAnd => "&&",
            TokenKind::OrOr => "||",
            TokenKind::Bang => "!",
            _ => "",
        }
    }
}

/// A comment, verbatim, with the line breaks around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// Where it is, including its delimiters.
    pub span: Span,
    /// Its bytes, exactly as written.
    pub text: Arc<str>,
    /// Line breaks between what came before and this comment. Capped at 2.
    pub nl_before: u8,
    /// Line breaks between this comment and what comes next. Capped at 2.
    pub nl_after: u8,
}

impl Comment {
    /// Does the comment start on its own line, rather than after code?
    pub fn own_line(&self) -> bool {
        self.nl_before >= 1
    }
}

/// A token with its position and the comments before it.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// What it is.
    pub kind: TokenKind,
    /// Its bytes, including the quotes of a string or the backslash of an escape.
    pub span: Span,
    /// The comments before it, in order.
    pub lead: Vec<Comment>,
    /// Line breaks between what came before and this token. Capped at 2.
    pub nl_before: u8,
    /// True when it was spelled as an ASCII alias or a `\` escape.
    pub ascii: bool,
}

/// Lex a source file. The result ends with an `Eof` token.
pub fn lex(src: &[u8]) -> Result<Vec<Token>, Diagnostic> {
    let limit = limits::MAX_SOURCE_BYTES;
    if src.len() > limit {
        return Err(Diagnostic::error(
            Code::E0014,
            format!(
                "source file is too large: {} bytes, and the limit is {}",
                src.len(),
                limits::grouped(limit as u64)
            ),
            Span::default(),
        ));
    }
    let text = std::str::from_utf8(src).map_err(|e| {
        let at = e.valid_up_to();
        let byte = src.get(at).copied().unwrap_or(0);
        Diagnostic::error(
            Code::E0001,
            format!("invalid UTF-8: byte {byte:#04x} at offset {at}"),
            Span::new(at, at.saturating_add(1)),
        )
    })?;
    if let Some((at, c)) = hidden_character(text) {
        return Err(hidden_error(
            c,
            Span::new(at, at.saturating_add(c.len_utf8())),
        ));
    }
    let mut lexer = Lexer {
        text,
        pos: 0,
        out: Vec::new(),
        pending: Vec::new(),
        nl: 0,
    };
    lexer.scan()?;
    Ok(lexer.out)
}

/// The first character of a source file that its reader cannot see, with its offset
/// (SPEC 2.10). The whole text is read before any token is: a string, a raw string and a
/// comment are not exempt, and no later rule of the lexer has to remember this one.
///
/// Four of these characters have a place. The tab and the line feed stand anywhere. The
/// carriage return stands before a line feed, as the two are one line ending; alone it
/// moves a terminal to the start of the line, and what follows it is written over what
/// came before. The byte order mark stands as the first character of the file.
fn hidden_character(text: &str) -> Option<(usize, char)> {
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if !is_hidden(c) {
            continue;
        }
        let has_a_place = match c {
            '\t' | '\n' => true,
            '\r' => matches!(chars.peek(), Some((_, '\n'))),
            '\u{FEFF}' => at == 0,
            _ => false,
        };
        if !has_a_place {
            return Some((at, c));
        }
    }
    None
}

fn hidden_error(c: char, span: Span) -> Diagnostic {
    if is_bidi_control(c) {
        return bidi_error(c, span);
    }
    let message = if c == '\r' {
        format!(
            "carriage return {} that no line feed follows: a terminal writes what comes after it over what came before",
            char_name(c)
        )
    } else if c.is_control() {
        format!(
            "control character {} in source: it can change what a terminal shows of the code",
            char_name(c)
        )
    } else {
        format!(
            "invisible character {} in source: the code would hold what its reader cannot see",
            char_name(c)
        )
    };
    let note = if c == '\r' {
        "a line ends with a line feed, or with a carriage return and a line feed; in a string, write a carriage return as `\\r`".to_string()
    } else if c == '\u{FEFF}' {
        "a byte order mark is allowed only as the first character of a file; in a string, write it as `\\u{feff}`".to_string()
    } else {
        format!(
            "a character that cannot be seen is rejected everywhere, including in strings and comments; in a string, write it as `\\u{{{:x}}}`",
            u32::from(c)
        )
    };
    Diagnostic::error(Code::E0015, message, span).note(note)
}

fn bidi_error(c: char, span: Span) -> Diagnostic {
    Diagnostic::error(
        Code::E0002,
        format!(
            "bidirectional control character {} in source: it can make code read differently from how it runs",
            char_name(c)
        ),
        span,
    )
    .note("bidirectional controls are rejected everywhere, including in strings and comments".to_string())
}

fn lexical_error(code: Code, message: String, span: Span) -> Diagnostic {
    Diagnostic::error(code, message, span)
}

struct Lexer<'a> {
    text: &'a str,
    pos: usize,
    out: Vec<Token>,
    pending: Vec<Comment>,
    nl: u8,
}

impl Lexer<'_> {
    fn peek(&self) -> Option<char> {
        self.text
            .get(self.pos..)
            .and_then(|rest| rest.chars().next())
    }

    fn peek_at(&self, ahead: usize) -> Option<char> {
        let mut chars = self.text.get(self.pos..).unwrap_or("").chars();
        for _ in 0..ahead {
            chars.next()?;
        }
        chars.next()
    }

    fn starts_with(&self, s: &str) -> bool {
        self.text
            .get(self.pos..)
            .is_some_and(|rest| rest.starts_with(s))
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos = self.pos.saturating_add(c.len_utf8());
        Some(c)
    }

    fn span_from(&self, start: usize) -> Span {
        Span::new(start, self.pos)
    }

    fn slice(&self, start: usize) -> &str {
        self.text.get(start..self.pos).unwrap_or("")
    }

    fn line_break(&mut self) {
        self.nl = self.nl.saturating_add(1).min(2);
    }

    fn take_newlines(&mut self) -> u8 {
        std::mem::replace(&mut self.nl, 0)
    }

    fn hand_newlines_to_pending(&mut self, nl: u8) {
        if let Some(last) = self.pending.last_mut() {
            last.nl_after = nl;
        }
    }

    fn err(&self, code: Code, message: String, start: usize) -> Diagnostic {
        lexical_error(code, message, self.span_from(start))
    }

    /// An error whose cause is that the input ended inside a construct that may run on:
    /// a block comment. The REPL reads on. A string or an escape cannot continue on the
    /// next line, so for those the end of the line is a plain error.
    fn err_open(&self, code: Code, message: String, start: usize) -> Diagnostic {
        self.err(code, message, start).incomplete()
    }

    fn scan(&mut self) -> Result<(), Diagnostic> {
        if self.starts_with("\u{FEFF}") {
            self.bump();
        }
        loop {
            self.white_space()?;
            self.comments()?;
            let nl = self.take_newlines();
            self.hand_newlines_to_pending(nl);
            if self.peek().is_none() {
                let lead = std::mem::take(&mut self.pending);
                self.out.push(Token {
                    kind: TokenKind::Eof,
                    span: self.span_from(self.pos),
                    lead,
                    nl_before: nl,
                    ascii: false,
                });
                return Ok(());
            }
            let start = self.pos;
            let c = self.peek().unwrap_or(' ');
            let (kind, ascii) = self.token(c, start)?;
            let lead = std::mem::take(&mut self.pending);
            self.out.push(Token {
                kind,
                span: self.span_from(start),
                lead,
                nl_before: nl,
                ascii,
            });
        }
    }

    fn white_space(&mut self) -> Result<(), Diagnostic> {
        loop {
            match self.peek() {
                Some(' ') | Some('\t') => {
                    self.bump();
                }
                Some('\n') => {
                    self.bump();
                    self.line_break();
                }
                // a carriage return stands only before a line feed (2.10): the two are
                // one line ending, and the line feed counts it
                Some('\r') => {
                    self.bump();
                }
                Some(c) if c.is_whitespace() => {
                    return Err(self.err(
                        Code::E0003,
                        format!(
                            "white space character {} is not allowed between tokens; use a space or a tab",
                            char_name(c)
                        ),
                        self.pos,
                    ));
                }
                _ => return Ok(()),
            }
        }
    }

    fn comments(&mut self) -> Result<(), Diagnostic> {
        while self.peek() == Some('#') || self.starts_with("/*") {
            let start = self.pos;
            let at_start = self.out.is_empty() && self.pending.is_empty();
            let nl_before = self.take_newlines().max(u8::from(at_start));
            self.hand_newlines_to_pending(nl_before);
            if self.peek() == Some('#') {
                self.bump();
                while let Some(c) = self.peek() {
                    if c == '\n' || c == '\r' {
                        break;
                    }
                    self.bump();
                }
            } else {
                self.bump();
                self.bump();
                let mut depth: u32 = 1;
                loop {
                    match self.peek() {
                        None => {
                            return Err(self.err_open(
                                Code::E0013,
                                "block comment is never closed: a `/*` needs a `*/`".to_string(),
                                start,
                            ));
                        }
                        Some('/') if self.peek_at(1) == Some('*') => {
                            self.bump();
                            self.bump();
                            depth = depth.saturating_add(1);
                        }
                        Some('*') if self.peek_at(1) == Some('/') => {
                            self.bump();
                            self.bump();
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                break;
                            }
                        }
                        Some(_) => {
                            self.bump();
                        }
                    }
                }
            }
            self.pending.push(Comment {
                span: self.span_from(start),
                text: Arc::from(self.slice(start)),
                nl_before,
                nl_after: 0,
            });
            self.white_space()?;
        }
        Ok(())
    }

    fn token(&mut self, c: char, start: usize) -> Result<(TokenKind, bool), Diagnostic> {
        match c {
            '0'..='9' => self.number(start).map(|k| (k, false)),
            '"' => self.string(start).map(|k| (k, false)),
            '`' => self.raw_string(start).map(|k| (k, false)),
            '\\' => self.escape(start).map(|name| (TokenKind::Ident(name), true)),
            'a'..='z' => self.alias_word(start),
            'A'..='Z' => Err(self.err(
                Code::E0004,
                format!(
                    "bare Latin text `{}`: identifiers are Elder runes or `\\` escapes, and keywords use their lower-case alias",
                    self.word()
                ),
                start,
            )),
            '_' => {
                match self.peek_at(1) {
                    Some(next) if next.is_alphanumeric() || next == '_' || is_runic(next) => {
                        Err(self.err(
                            Code::E0004,
                            format!(
                                "`_{}` is not an identifier: an identifier starts with an Elder rune, and `_` alone is the wildcard",
                                self.word().trim_start_matches('_')
                            ),
                            start,
                        ))
                    }
                    _ => {
                        self.bump();
                        Ok((TokenKind::Underscore, false))
                    }
                }
            }
            '(' => self.punct(TokenKind::LParen),
            ')' => self.punct(TokenKind::RParen),
            '{' => self.punct(TokenKind::LBrace),
            '}' => self.punct(TokenKind::RBrace),
            '[' => self.punct(TokenKind::LBracket),
            ']' => self.punct(TokenKind::RBracket),
            ',' => self.punct(TokenKind::Comma),
            ';' => self.punct(TokenKind::Semi),
            ':' => self.punct(TokenKind::Colon),
            '.' => self.punct(TokenKind::Dot),
            '+' => self.punct(TokenKind::Plus),
            '*' => self.punct(TokenKind::Star),
            '/' => self.punct(TokenKind::Slash),
            '%' => self.punct(TokenKind::Percent),
            '-' => self.punct2("->", TokenKind::Arrow, TokenKind::Minus),
            '=' => self.punct3("=>", TokenKind::FatArrow, "==", TokenKind::EqEq, TokenKind::Assign),
            '!' => self.punct2("!=", TokenKind::NotEq, TokenKind::Bang),
            '<' => self.punct2("<=", TokenKind::Le, TokenKind::Lt),
            '>' => self.punct2(">=", TokenKind::Ge, TokenKind::Gt),
            '&' if self.starts_with("&&") => {
                self.bump();
                self.punct(TokenKind::AndAnd)
            }
            '&' => Err(self.err(
                Code::E0003,
                "a single `&` is not an operator; logical and is `&&`".to_string(),
                start,
            )),
            '|' => self.punct2("||", TokenKind::OrOr, TokenKind::Pipe),
            c if runes::is_elder(c) => self.rune_identifier(start).map(|k| (k, false)),
            c if is_runic(c) => {
                let mut d = Diagnostic::error(
                    Code::E0006,
                    format!(
                        "{} is not one of the 24 Elder runes used for identifiers",
                        char_name(c)
                    ),
                    self.span_from(start),
                );
                if is_runic_punctuation(c) {
                    d = d.note("runic punctuation is reserved and unused in Erilaz v0".to_string());
                } else if runes::younger_value(c).is_some() {
                    d = d.note(format!(
                        "{} is a Younger digit: it is only a digit inside a `0y` literal",
                        char_name(c)
                    ));
                }
                Err(d)
            }
            _ => Err(self.err(
                Code::E0003,
                format!("unexpected character {}", char_quoted(c)),
                start,
            )),
        }
    }

    fn punct(&mut self, kind: TokenKind) -> Result<(TokenKind, bool), Diagnostic> {
        self.bump();
        Ok((kind, false))
    }

    fn punct2(
        &mut self,
        two: &str,
        long: TokenKind,
        short: TokenKind,
    ) -> Result<(TokenKind, bool), Diagnostic> {
        if self.starts_with(two) {
            self.bump();
            self.bump();
            Ok((long, false))
        } else {
            self.punct(short)
        }
    }

    fn punct3(
        &mut self,
        first: &str,
        long: TokenKind,
        second: &str,
        long_b: TokenKind,
        short: TokenKind,
    ) -> Result<(TokenKind, bool), Diagnostic> {
        if self.starts_with(first) {
            self.bump();
            self.bump();
            Ok((long, false))
        } else {
            self.punct2(second, long_b, short)
        }
    }

    /// The run of ASCII letters and digits from here, for a message.
    fn word(&self) -> String {
        self.text
            .get(self.pos..)
            .unwrap_or("")
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect()
    }

    fn rune_identifier(&mut self, start: usize) -> Result<TokenKind, Diagnostic> {
        let mut name = String::new();
        loop {
            match self.peek() {
                Some(c) if runes::is_elder(c) => {
                    name.push(c);
                    self.bump();
                }
                Some(c) if c.is_ascii_digit() || c == '_' => {
                    name.push(c);
                    self.bump();
                }
                Some(c) if is_runic(c) => {
                    let span = self.span_from(self.pos);
                    self.bump();
                    return Err(Diagnostic::error(
                        Code::E0006,
                        format!(
                            "{} inside the identifier `{}` is not one of the 24 Elder runes",
                            char_name(c),
                            name
                        ),
                        span.join(self.span_from(start)),
                    )
                    .note("identifiers use the 24 runes of the alphabet table; write the name with `\\` escapes on a keyboard".to_string()));
                }
                Some(c) if c.is_ascii_alphabetic() => {
                    return Err(self.err(
                        Code::E0004,
                        format!(
                            "bare Latin text `{}` after the identifier `{}`: an ASCII word is not an identifier",
                            self.word(),
                            name
                        ),
                        start,
                    )
                    .note("a keyword alias must stand alone: put a space before it, or write the identifier as `\\` escapes".to_string()));
                }
                Some('\\') => {
                    return Err(self.err(
                        Code::E0004,
                        format!(
                            "a `\\` escape cannot continue the rune identifier `{}`: use one spelling for the whole name",
                            name
                        ),
                        start,
                    ));
                }
                _ => break,
            }
        }
        let mut chars = name.chars();
        let single = chars.next().filter(|_| chars.next().is_none());
        Ok(match single.and_then(runes::elder).and_then(|e| e.kw) {
            Some(kw) => TokenKind::Keyword(kw),
            None => TokenKind::Ident(Arc::from(name.as_str())),
        })
    }

    fn alias_word(&mut self, start: usize) -> Result<(TokenKind, bool), Diagnostic> {
        let mut word = String::new();
        while let Some(c) = self.peek().filter(|c| c.is_ascii_lowercase()) {
            word.push(c);
            self.bump();
        }
        match self.peek() {
            Some(c) if c.is_alphanumeric() || c == '_' || is_runic(c) => {
                let known = runes::elder_by_alias(&word).is_some();
                let what = if known {
                    "an ASCII alias"
                } else {
                    "an ASCII word"
                };
                return Err(self.err(
                    Code::E0004,
                    format!(
                        "`{word}{c}` is not valid: {what} must stand alone; an identifier is Elder runes or `\\` escapes"
                    ),
                    start,
                ));
            }
            Some('\\') if runes::elder_by_alias(&word).is_some() => {
                return Err(self.err(
                    Code::E0004,
                    format!(
                        "the alias `{word}` must be followed by a space or a delimiter, not a `\\` escape"
                    ),
                    start,
                ));
            }
            _ => {}
        }
        match runes::elder_by_alias(&word) {
            Some(entry) => match entry.kw {
                Some(kw) => Ok((TokenKind::Keyword(kw), true)),
                None => Err(self.err(
                    Code::E0007,
                    format!(
                        "`{word}` is a reserved word: it is the alias of the rune for a keyword that v0 does not bind"
                    ),
                    start,
                )),
            },
            None => Err(self.err(
                Code::E0004,
                format!(
                    "bare Latin word `{word}`: identifiers are Elder runes or `\\` escapes, and `{word}` is not a keyword alias"
                ),
                start,
            )),
        }
    }

    fn escape(&mut self, start: usize) -> Result<Arc<str>, Diagnostic> {
        self.bump();
        let mut name = String::new();
        loop {
            match self.peek() {
                None | Some('\\') => break,
                Some(c) if c.is_ascii_digit() || c == '_' => {
                    if name.is_empty() {
                        return Err(self.err(
                            Code::E0005,
                            format!(
                                "a `\\` escape starts with an escape key, not `{c}`; the keys are {}",
                                runes::ESCAPE_KEYS
                            ),
                            start,
                        ));
                    }
                    name.push(c);
                    self.bump();
                }
                Some(c) if is_runic(c) => {
                    return Err(self.err(
                        Code::E0004,
                        format!(
                            "a `\\` escape and a rune cannot be mixed in one identifier: `{}` is followed by a rune",
                            self.slice(start)
                        ),
                        start,
                    ));
                }
                Some(c) => match runes::key_rune(c) {
                    Some(r) => {
                        name.push(r);
                        self.bump();
                    }
                    None if c.is_ascii_alphabetic() => {
                        return Err(self.err(
                            Code::E0005,
                            format!(
                                "`{c}` is not an escape key; the keys are {} (there are no digraphs: `\\x` is one rune and `\\th` is two)",
                                runes::ESCAPE_KEYS
                            ),
                            start,
                        ));
                    }
                    None => break,
                },
            }
        }
        let mut chars = name.chars();
        let single = chars.next().filter(|_| chars.next().is_none());
        if let Some(kw) = single.and_then(runes::elder).and_then(|e| e.kw) {
            return Err(self.err(
                Code::E0008,
                format!(
                    "a one-rune identifier cannot be a keyword: `{}` is the keyword `{}`",
                    self.slice(start),
                    kw.alias()
                ),
                start,
            )
            .note("the rune that a keyword uses is unavailable for a one-rune name; add a second rune".to_string()));
        }
        if name.is_empty() {
            let found = self
                .peek()
                .map(char_quoted)
                .unwrap_or_else(|| "end of input".to_string());
            return Err(self.err(
                Code::E0005,
                format!(
                    "a `\\` must be followed by at least one escape key, and {found} follows; the keys are {}",
                    runes::ESCAPE_KEYS
                ),
                start,
            ));
        }
        Ok(Arc::from(name.as_str()))
    }

    /// Digits that satisfy `is_digit`, with single underscores between them.
    fn digits(
        &mut self,
        start: usize,
        is_digit: impl Fn(char) -> bool,
    ) -> Result<String, Diagnostic> {
        let mut out = String::new();
        let mut after_underscore = false;
        loop {
            match self.peek() {
                Some(c) if is_digit(c) => {
                    out.push(c);
                    after_underscore = false;
                    self.bump();
                }
                Some('_') => {
                    if out.is_empty() || after_underscore {
                        return Err(self.err(
                            Code::E0009,
                            "an underscore in a number separates two digits".to_string(),
                            start,
                        ));
                    }
                    after_underscore = true;
                    self.bump();
                }
                _ => break,
            }
        }
        if after_underscore {
            return Err(self.err(
                Code::E0009,
                "a number may not end with an underscore".to_string(),
                start,
            ));
        }
        Ok(out)
    }

    fn number(&mut self, start: usize) -> Result<TokenKind, Diagnostic> {
        let kind = if self.starts_with("0x") || self.starts_with("0y") {
            let younger = self.starts_with("0y");
            self.bump();
            self.bump();
            let digits = self.digits(start, |c| {
                if younger {
                    runes::younger_value(c).is_some()
                } else {
                    c.is_ascii_hexdigit()
                }
            })?;
            if digits.is_empty() {
                let next = self
                    .peek()
                    .map(char_quoted)
                    .unwrap_or_else(|| "nothing".to_string());
                let hint = if !younger && self.peek().and_then(runes::younger_value).is_some() {
                    "an Elder rune is not a hex digit; `0y` takes Younger runes".to_string()
                } else if younger && self.peek().is_some_and(runes::is_elder) {
                    "that Elder rune is not a Younger digit".to_string()
                } else if younger {
                    "`0y` must be followed by a Younger digit".to_string()
                } else {
                    "`0x` must be followed by a hex digit".to_string()
                };
                return Err(self.err(
                    Code::E0009,
                    format!(
                        "the prefix `{}` is followed by {next}: {hint}",
                        self.slice(start)
                    ),
                    start,
                ));
            }
            let mut value: u64 = 0;
            for c in digits.chars() {
                let d = if younger {
                    u64::from(runes::younger_value(c).unwrap_or(0))
                } else {
                    u64::from(c.to_digit(16).unwrap_or(0))
                };
                value = match value.checked_mul(16).and_then(|v| v.checked_add(d)) {
                    Some(v) => v,
                    None => {
                        return Err(self.err(
                            Code::E0010,
                            format!(
                                "integer literal `{}` is out of range for `Int`, a 64-bit signed integer",
                                self.slice(start)
                            ),
                            start,
                        ));
                    }
                };
            }
            i64::try_from(value).map(TokenKind::Int).map_err(|_| {
                self.err(
                    Code::E0010,
                    format!(
                        "integer literal `{}` is out of range for `Int`: the largest is {}",
                        self.slice(start),
                        i64::MAX
                    ),
                    start,
                )
            })?
        } else {
            if self.starts_with("0b")
                || self.starts_with("0o")
                || self.starts_with("0B")
                || self.starts_with("0O")
            {
                return Err(self.err(
                    Code::E0009,
                    format!(
                        "`{}`: the only numeric prefixes are `0x` for hex and `0y` for Younger hex",
                        self.word()
                    ),
                    start,
                ));
            }
            let whole = self.digits(start, |c| c.is_ascii_digit())?;
            if whole.len() > 1 && whole.starts_with('0') {
                return Err(self.err(
                    Code::E0009,
                    format!(
                        "a number may not start with `0` followed by a digit: `{}`; use `0x` or `0y` for another radix",
                        self.word()
                    ),
                    start,
                ));
            }
            let mut text = whole;
            let mut is_float = false;
            if self.peek() == Some('.') && self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) {
                self.bump();
                let fraction = self.digits(start, |c| c.is_ascii_digit())?;
                text.push('.');
                text.push_str(&fraction);
                is_float = true;
            }
            if self.peek().is_some_and(|c| c == 'e' || c == 'E')
                && (self.peek_at(1).is_some_and(|c| c.is_ascii_digit())
                    || (self.peek_at(1).is_some_and(|c| c == '+' || c == '-')
                        && self.peek_at(2).is_some_and(|c| c.is_ascii_digit())))
            {
                self.bump();
                text.push('e');
                if self.peek().is_some_and(|c| c == '+' || c == '-') {
                    text.push(self.bump().unwrap_or('+'));
                }
                let exponent = self.digits(start, |c| c.is_ascii_digit())?;
                text.push_str(&exponent);
                is_float = true;
            }
            if is_float {
                let value: f64 = text.parse().unwrap_or(f64::NAN);
                let nonzero = digits_of(&text).any(|d| d != '0');
                if value.is_infinite() {
                    return Err(self.err(
                        Code::E0011,
                        format!(
                            "float literal `{}` is out of range for `Float`",
                            self.slice(start)
                        ),
                        start,
                    ));
                }
                if value == 0.0 && nonzero {
                    return Err(self.err(
                        Code::E0011,
                        format!(
                            "float literal `{}` underflows to zero; it is out of range for `Float`",
                            self.slice(start)
                        ),
                        start,
                    ));
                }
                TokenKind::Float(value)
            } else {
                text.parse::<i64>().map(TokenKind::Int).map_err(|_| {
                    self.err(
                        Code::E0010,
                        format!(
                            "integer literal `{}` is out of range for `Int`: the largest is {}",
                            self.slice(start),
                            i64::MAX
                        ),
                        start,
                    )
                })?
            }
        };
        match self.peek() {
            Some(c) if c.is_ascii_alphabetic() || c == '_' || is_runic(c) => {
                let hint = if is_runic(c) {
                    "a number may not be followed by a rune; put a space between them".to_string()
                } else if c == '_' {
                    "an underscore in a number separates two digits".to_string()
                } else {
                    "a number may not be followed by a letter; a keyword alias needs a space before it".to_string()
                };
                Err(self.err(
                    Code::E0009,
                    format!("`{}` is not a number: {hint}", self.slice(start)),
                    start,
                ))
            }
            _ => Ok(kind),
        }
    }

    fn string(&mut self, start: usize) -> Result<TokenKind, Diagnostic> {
        self.bump();
        let mut out = String::new();
        loop {
            match self.bump() {
                None => {
                    return Err(self.err(
                        Code::E0012,
                        "string literal is not closed: a `\"` is missing".to_string(),
                        start,
                    ));
                }
                Some('\n') | Some('\r') => {
                    return Err(self.err(
                        Code::E0012,
                        "string literal is not closed on its line: a `\"` is missing, or the string contains a bare line ending".to_string(),
                        start,
                    ));
                }
                Some('"') => break,
                Some('\\') => {
                    let c = self.bump().ok_or_else(|| {
                        self.err(
                            Code::E0012,
                            "string literal is not closed".to_string(),
                            start,
                        )
                    })?;
                    match c {
                        '\\' => out.push('\\'),
                        '"' => out.push('"'),
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        'r' => out.push('\r'),
                        '0' => out.push('\0'),
                        'u' => {
                            if self.peek() != Some('{') {
                                return Err(self.err(
                                    Code::E0012,
                                    "a `\\u` escape is `\\u{hex}`".to_string(),
                                    start,
                                ));
                            }
                            self.bump();
                            let hex = self.digits(start, |c| c.is_ascii_hexdigit())?;
                            if hex.is_empty() || hex.len() > 6 || self.peek() != Some('}') {
                                return Err(self.err(
                                    Code::E0012,
                                    "a `\\u{hex}` escape has one to six hex digits and ends with `}`".to_string(),
                                    start,
                                ));
                            }
                            self.bump();
                            let value = u32::from_str_radix(&hex, 16).unwrap_or(u32::MAX);
                            match char::from_u32(value) {
                                Some(c) => out.push(c),
                                None => {
                                    return Err(self.err(
                                        Code::E0012,
                                        format!(
                                            "`\\u{{{hex}}}` does not name a character: surrogates and values above U+10FFFF are not allowed"
                                        ),
                                        start,
                                    ));
                                }
                            }
                        }
                        other => {
                            return Err(self.err(
                                Code::E0012,
                                format!(
                                    "`\\{}` is not a string escape; the escapes are `\\\\`, `\\\"`, `\\n`, `\\t`, `\\r`, `\\0` and `\\u{{hex}}`",
                                    escape_message(&other.to_string())
                                ),
                                start,
                            ));
                        }
                    }
                }
                // Of the control characters only the tab can be here: the line endings are
                // taken above, and the others never reach the lexer (`hidden_character`).
                Some(c) => out.push(c),
            }
        }
        Ok(TokenKind::Str(Arc::from(out.as_str())))
    }

    fn raw_string(&mut self, start: usize) -> Result<TokenKind, Diagnostic> {
        self.bump();
        let content_start = self.pos;
        loop {
            match self.peek() {
                None => {
                    return Err(self.err(
                        Code::E0012,
                        "raw string is never closed: a `` ` `` needs a `` ` ``".to_string(),
                        start,
                    ));
                }
                Some('`') => break,
                Some(_) => {
                    self.bump();
                }
            }
        }
        let content_end = self.pos;
        self.bump();
        let content = self.text.get(content_start..content_end).unwrap_or("");
        Ok(TokenKind::Str(Arc::from(content)))
    }
}

fn digits_of(text: &str) -> impl Iterator<Item = char> {
    text.chars().filter(|c| c.is_ascii_digit())
}

/// Show an unknown escape character without printing a control character.
fn escape_message(c: &str) -> String {
    erilaz_core::diag::escape_for_echo(c)
}
