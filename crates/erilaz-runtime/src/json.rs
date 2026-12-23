//! JSON values, the strict parser of RFC 8259, and the text of a value.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::rc::Rc;

use erilaz_core::limits::{JSON_MAX_BYTES, JSON_MAX_DEPTH, JSON_MAX_NODES};

use crate::value::{Charge, LIST_ELEMENT, MAP_ENTRY, Text};

/// A shared JSON value.
pub type JsonRef = Rc<Json>;

/// A JSON value, how deep it is, and what it counts for.
pub struct Json {
    /// What it is.
    pub node: Node,
    /// One more than its deepest part.
    pub depth: u32,
    _charge: Charge,
}

/// The kinds of JSON value.
pub enum Node {
    /// `null`.
    Null,
    /// A Boolean.
    Bool(bool),
    /// A number without fraction and exponent.
    Int(i64),
    /// Any other number.
    Float(f64),
    /// A string.
    Str(Text),
    /// An array.
    List(Vec<JsonRef>),
    /// An object, in the order of its keys. No key stands in it twice.
    Map(Vec<(Text, JsonRef)>),
}

impl Json {
    /// A value of this kind.
    pub fn new(node: Node) -> JsonRef {
        let size = |n: usize, each: u64| u64::try_from(n).unwrap_or(u64::MAX).saturating_mul(each);
        let (inner, bytes) = match &node {
            Node::List(items) => (
                items.iter().map(|j| j.depth).max(),
                size(items.len(), LIST_ELEMENT),
            ),
            Node::Map(entries) => (
                entries.iter().map(|(_, j)| j.depth).max(),
                size(entries.len(), MAP_ENTRY),
            ),
            _ => (None, 0),
        };
        Rc::new(Json {
            node,
            depth: inner.unwrap_or(0).saturating_add(1),
            _charge: Charge::new(bytes),
        })
    }

    /// What `\json_kind` says of it.
    pub fn kind(&self) -> &'static str {
        match self.node {
            Node::Null => "null",
            Node::Bool(_) => "bool",
            Node::Int(_) => "int",
            Node::Float(_) => "float",
            Node::Str(_) => "str",
            Node::List(_) => "list",
            Node::Map(_) => "map",
        }
    }
}

/// Are two JSON values equal? An integer and a float never are. The order of the keys of
/// an object does not matter. Shared parts are compared once.
pub fn equal(a: &Json, b: &Json) -> bool {
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut work = vec![(a, b)];
    while let Some((a, b)) = work.pop() {
        let same = match (&a.node, &b.node) {
            (Node::Null, Node::Null) => true,
            (Node::Bool(x), Node::Bool(y)) => x == y,
            (Node::Int(x), Node::Int(y)) => x == y,
            (Node::Float(x), Node::Float(y)) => x == y,
            (Node::Str(x), Node::Str(y)) => **x == **y,
            (Node::List(x), Node::List(y)) => {
                if seen.insert((x.as_ptr().addr(), y.as_ptr().addr())) {
                    work.extend(x.iter().zip(y).map(|(p, q)| (&**p, &**q)));
                }
                x.len() == y.len()
            }
            (Node::Map(x), Node::Map(y)) => {
                if x.len() != y.len() {
                    return false;
                }
                if seen.insert((x.as_ptr().addr(), y.as_ptr().addr())) {
                    let right: HashMap<&str, &JsonRef> = y.iter().map(|(k, v)| (&**k, v)).collect();
                    for (key, v) in x {
                        match right.get(&**key) {
                            Some(w) => work.push((v, w)),
                            None => return false,
                        }
                    }
                }
                true
            }
            _ => false,
        };
        if !same {
            return false;
        }
    }
    true
}

// ----- parsing -----

/// Parse a JSON document. The error names the position.
pub fn parse(text: &str) -> Result<JsonRef, String> {
    if text.len() > JSON_MAX_BYTES {
        return Err(format!(
            "the document is larger than {JSON_MAX_BYTES} bytes"
        ));
    }
    let mut p = Parser {
        text,
        at: 0,
        nodes: 0,
    };
    let result = p.value(1).and_then(|v| {
        p.space();
        match p.peek() {
            None => Ok(v),
            Some(_) => Err("text after the value".to_string()),
        }
    });
    result.map_err(|what| {
        let before = text.get(..p.at).unwrap_or(text);
        let line = before.matches('\n').count().saturating_add(1);
        let col = before
            .rsplit('\n')
            .next()
            .map_or(0, |l| l.chars().count())
            .saturating_add(1);
        format!("line {line}, column {col}: {what}")
    })
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
    nodes: usize,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        self.text.get(self.at..).unwrap_or("")
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn step(&mut self, c: char) {
        self.at = self.at.saturating_add(c.len_utf8());
    }

    fn space(&mut self) {
        while let Some(c @ (' ' | '\t' | '\n' | '\r')) = self.peek() {
            self.step(c);
        }
    }

    fn eat(&mut self, c: char) -> bool {
        let found = self.peek() == Some(c);
        if found {
            self.step(c);
        }
        found
    }

    fn word(&mut self, word: &str, node: Node) -> Result<JsonRef, String> {
        if !self.rest().starts_with(word) {
            return Err("this is not a JSON value".to_string());
        }
        self.at = self.at.saturating_add(word.len());
        Ok(Json::new(node))
    }

    fn value(&mut self, depth: u32) -> Result<JsonRef, String> {
        self.space();
        self.nodes = self.nodes.saturating_add(1);
        if self.nodes > JSON_MAX_NODES {
            return Err(format!("more than {JSON_MAX_NODES} values"));
        }
        match self.peek() {
            None => Err("the document ends where a value is expected".to_string()),
            Some('n') => self.word("null", Node::Null),
            Some('t') => self.word("true", Node::Bool(true)),
            Some('f') => self.word("false", Node::Bool(false)),
            Some('"') => Ok(Json::new(Node::Str(Text::new(self.string()?)))),
            Some('-' | '0'..='9') => self.number(),
            Some('[' | '{') if depth > JSON_MAX_DEPTH => {
                Err(format!("nested deeper than {JSON_MAX_DEPTH} levels"))
            }
            Some('[') => self.array(depth),
            Some('{') => self.object(depth),
            Some(_) => Err("this is not a JSON value".to_string()),
        }
    }

    fn array(&mut self, depth: u32) -> Result<JsonRef, String> {
        self.step('[');
        let mut items = Vec::new();
        self.space();
        if self.eat(']') {
            return Ok(Json::new(Node::List(items)));
        }
        loop {
            items.push(self.value(depth.saturating_add(1))?);
            self.space();
            if self.eat(']') {
                return Ok(Json::new(Node::List(items)));
            }
            if !self.eat(',') {
                return Err("expected `,` or `]`".to_string());
            }
        }
    }

    fn object(&mut self, depth: u32) -> Result<JsonRef, String> {
        self.step('{');
        let mut entries = Vec::new();
        let mut keys = HashSet::new();
        self.space();
        if self.eat('}') {
            return Ok(Json::new(Node::Map(entries)));
        }
        loop {
            self.space();
            if self.peek() != Some('"') {
                return Err("expected a key in double quotes".to_string());
            }
            let start = self.at;
            let key: Rc<str> = self.string()?.into();
            if !keys.insert(Rc::clone(&key)) {
                self.at = start;
                return Err("this key stands twice in one object".to_string());
            }
            self.space();
            if !self.eat(':') {
                return Err("expected `:`".to_string());
            }
            let value = self.value(depth.saturating_add(1))?;
            entries.push((Text::new(key), value));
            self.space();
            if self.eat('}') {
                return Ok(Json::new(Node::Map(entries)));
            }
            if !self.eat(',') {
                return Err("expected `,` or `}`".to_string());
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.step('"');
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return Err("the string is not closed".to_string()),
                Some('"') => {
                    self.step('"');
                    return Ok(out);
                }
                Some('\\') => {
                    let start = self.at;
                    match self.escape() {
                        Some(c) => out.push(c),
                        None => {
                            self.at = start;
                            return Err("this escape is not accepted".to_string());
                        }
                    }
                }
                Some(c) if u32::from(c) < 0x20 => {
                    return Err("a control character must be escaped".to_string());
                }
                Some(c) => {
                    self.step(c);
                    out.push(c);
                }
            }
        }
    }

    fn escape(&mut self) -> Option<char> {
        self.step('\\');
        let c = self.peek()?;
        self.step(c);
        Some(match c {
            '"' | '\\' | '/' => c,
            'b' => '\u{8}',
            'f' => '\u{c}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' => {
                let mut code = 0u32;
                for _ in 0..4 {
                    let digit = self.peek()?;
                    self.step(digit);
                    code = (code << 4) | digit.to_digit(16)?;
                }
                // A surrogate, alone or in a pair, names no character.
                char::from_u32(code)?
            }
            _ => return None,
        })
    }

    fn digits(&mut self) -> usize {
        let start = self.at;
        while let Some(c @ '0'..='9') = self.peek() {
            self.step(c);
        }
        self.at.saturating_sub(start)
    }

    fn number(&mut self) -> Result<JsonRef, String> {
        let start = self.at;
        let whole = self.number_text();
        let text = self.text.get(start..self.at).unwrap_or("").to_string();
        let result = whole.and_then(|whole| number(&text, whole));
        if result.is_err() {
            self.at = start;
        }
        result.map(Json::new)
    }

    /// Go past a number. Says whether it is an integer.
    fn number_text(&mut self) -> Result<bool, String> {
        self.eat('-');
        let zero = self.peek() == Some('0');
        let n = self.digits();
        if n == 0 {
            return Err("a digit is missing".to_string());
        }
        if zero && n > 1 {
            return Err("a number does not start with 0".to_string());
        }
        let mut whole = true;
        if self.eat('.') {
            whole = false;
            if self.digits() == 0 {
                return Err("a digit is missing after `.`".to_string());
            }
        }
        if self.eat('e') || self.eat('E') {
            whole = false;
            let _ = self.eat('+') || self.eat('-');
            if self.digits() == 0 {
                return Err("a digit is missing in the exponent".to_string());
            }
        }
        Ok(whole)
    }
}

fn number(text: &str, whole: bool) -> Result<Node, String> {
    if whole {
        return text
            .parse::<i64>()
            .map(Node::Int)
            .map_err(|_| "the integer does not fit in 64 bits".to_string());
    }
    let digits: String = text
        .split(['e', 'E'])
        .next()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    let significant = digits.trim_matches('0').len();
    if significant > 17 {
        return Err("the number has more digits than a float can hold".to_string());
    }
    let x: f64 = text
        .parse()
        .map_err(|_| "this is not a number".to_string())?;
    if x.is_infinite() || (x == 0.0 && significant > 0) {
        return Err("the number is out of the range of a float".to_string());
    }
    Ok(Node::Float(x))
}

// ----- text -----

/// Why a JSON value has no text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoText {
    /// It holds a NaN or an infinity.
    NotFinite,
    /// It is longer than the limit.
    TooLong,
}

/// How the text of a JSON value is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// On one line, without spaces.
    Compact,
    /// Indented by two spaces.
    Pretty,
    /// Compact, and a float that is not finite is written as its name. For a display,
    /// which cannot fail.
    Display,
}

/// The text of a JSON value, of at most `limit` bytes.
pub fn text(j: &Json, layout: Layout, limit: usize) -> Result<String, NoText> {
    let mut out = String::new();
    write_json(&mut out, j, layout, 0, limit)?;
    Ok(out)
}

/// Values are nested no deeper than [`erilaz_core::limits::MAX_DECODE_DEPTH`], so this
/// can recurse.
fn write_json(
    out: &mut String,
    j: &Json,
    layout: Layout,
    level: usize,
    limit: usize,
) -> Result<(), NoText> {
    let line = |out: &mut String, level: usize| {
        if layout == Layout::Pretty {
            out.push('\n');
            out.extend(std::iter::repeat_n("  ", level));
        }
    };
    let inside = level.saturating_add(1);
    match &j.node {
        Node::Null => out.push_str("null"),
        Node::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Node::Int(n) => {
            let _ = write!(out, "{n}");
        }
        Node::Float(x) if x.is_finite() || layout == Layout::Display => {
            let _ = write!(out, "{x:?}");
        }
        Node::Float(_) => return Err(NoText::NotFinite),
        Node::Str(s) => write_string(out, s),
        Node::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                line(out, inside);
                write_json(out, item, layout, inside, limit)?;
            }
            if !items.is_empty() {
                line(out, level);
            }
            out.push(']');
        }
        Node::Map(entries) => {
            out.push('{');
            for (i, (key, value)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                line(out, inside);
                write_string(out, key);
                out.push(':');
                if layout == Layout::Pretty {
                    out.push(' ');
                }
                write_json(out, value, layout, inside, limit)?;
            }
            if !entries.is_empty() {
                line(out, level);
            }
            out.push('}');
        }
    }
    if out.len() > limit {
        return Err(NoText::TooLong);
    }
    Ok(())
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(s: &str) -> Result<String, String> {
        parse(s).map(|j| text(&j, Layout::Compact, usize::MAX).unwrap())
    }

    #[test]
    fn what_is_accepted_is_written_back() {
        for (from, to) in [
            (" [1, 2.50, -3e2] ", "[1,2.5,-300.0]"),
            ("{\"b\":null,\"a\":[]}", "{\"b\":null,\"a\":[]}"),
            ("\"\\u0041\\n\\/\"", "\"A\\n/\""),
            ("9223372036854775807", "9223372036854775807"),
            ("0.1", "0.1"),
            ("1e400000000000000000000", ""),
        ] {
            match round(from) {
                Ok(got) => assert_eq!(got, to),
                Err(_) => assert_eq!(to, "", "{from}"),
            }
        }
        let pretty = parse("{\"a\":[1,{}],\"b\":[]}").unwrap();
        assert_eq!(
            text(&pretty, Layout::Pretty, usize::MAX).unwrap(),
            "{\n  \"a\": [\n    1,\n    {}\n  ],\n  \"b\": []\n}"
        );
    }

    #[test]
    fn what_rfc_8259_does_not_allow_is_refused() {
        for bad in [
            "",
            " ",
            "01",
            "-",
            "-01",
            "1.",
            ".5",
            "+1",
            "1e",
            "1e+",
            "NaN",
            "Infinity",
            "'a'",
            "[1,]",
            "{\"a\":1,}",
            "{a:1}",
            "[1 2]",
            "[1",
            "{\"a\"",
            "{\"a\":",
            "\"a",
            "\"\\x\"",
            "\"\u{1}\"",
            "\"a\nb\"",
            "// a\n1",
            "1 2",
            "\u{feff}1",
            "nul",
            "truee",
            "\u{a0}1",
            "\"\\ud800\"",
            "\"\\ud83d\\ude00\"",
            "\"\\u12\"",
            "{\"a\":1,\"a\":2}",
            "{\"a\":1,\"\\u0061\":2}",
            "9223372036854775808",
            "1e999",
            "1e-999",
            "0.1234567890123456789",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} was accepted");
        }
    }

    #[test]
    fn an_error_names_its_position() {
        assert_eq!(
            parse("{\n  \"a\": 01}").err().unwrap(),
            "line 2, column 8: a number does not start with 0"
        );
    }

    #[test]
    fn nesting_is_limited_exactly() {
        let nested = |n: usize| "[".repeat(n) + &"]".repeat(n);
        assert!(parse(&nested(128)).is_ok());
        assert!(parse(&nested(129)).is_err());
        assert!(parse(&"[".repeat(1_000_000)).is_err());
    }

    #[test]
    fn values_that_share_their_parts_compare_in_linear_time() {
        let twice = || {
            (0..100).fold(Json::new(Node::Int(1)), |j, _| {
                Json::new(Node::List(vec![Rc::clone(&j), j]))
            })
        };
        assert!(equal(&twice(), &twice()));
        assert!(!equal(&parse("1").unwrap(), &parse("1.0").unwrap()));
        assert!(equal(
            &parse("{\"a\":1,\"b\":2}").unwrap(),
            &parse("{\"b\":2,\"a\":1}").unwrap()
        ));
    }
}
