//! The one data table of the built-in functions.
//!
//! A signature is written here as `SPEC.md` section 11 writes it, and parsed from that
//! text. `cargo test -p erilaz --test spec_tables` holds this table to that section, row
//! by row, so what the spec says of a function is what the checker checks.

use std::collections::HashMap;
use std::rc::Rc;

use erilaz_core::runes::keys_to_runes;

use crate::types::Type;

/// What the Grant column of the spec says of a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grant {
    /// It needs nothing.
    None,
    /// It reads a file: `--allow-read`.
    Read,
    /// It writes a file: `--allow-write`.
    Write,
    /// It reads the environment: `--allow-env`.
    Env,
    /// It changes its first argument.
    Mutates,
    /// Its type must have a JSON form.
    Json,
}

macro_rules! builtins {
    ($($id:ident $keys:literal $sig:literal $grant:ident)*) => {
        /// A built-in function.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[allow(missing_docs)]
        pub enum Builtin { $($id),* }

        impl Builtin {
            /// Every built-in function, in the order of the spec.
            pub const ALL: &[Builtin] = &[$(Builtin::$id),*];

            /// Its name as escape keys, without the backslash.
            pub fn keys(self) -> &'static str {
                match self { $(Builtin::$id => $keys),* }
            }

            /// Its type, as the spec writes it.
            pub fn signature(self) -> &'static str {
                match self { $(Builtin::$id => $sig),* }
            }

            /// Its Grant column.
            pub fn grant(self) -> Grant {
                match self { $(Builtin::$id => Grant::$grant),* }
            }
        }
    };
}

builtins! {
    Print "print" "(s: Str) -> Unit" None
    Println "println" "(s: Str) -> Unit" None
    Eprint "eprint" "(s: Str) -> Unit" None
    Eprintln "eprintln" "(s: Str) -> Unit" None
    PrintRaw "print_raw" "(s: Str) -> Unit" None
    EprintRaw "eprint_raw" "(s: Str) -> Unit" None
    Show "show" "(s: Str) -> Str" None
    ReadLine "read_line" "() -> Result<Option<Str>, Str>" None
    ReadAll "read_all" "() -> Result<Str, Str>" None
    Args "args" "() -> List<Str>" None
    Exit "exit" "(code: Int) -> Never" None
    ReadText "read_text" "(path: Path) -> Result<Str, Str>" Read
    WriteText "write_text" "(path: Path, text: Str) -> Result<Unit, Str>" Write
    AppendText "append_text" "(path: Path, text: Str) -> Result<Unit, Str>" Write
    ReadBytes "read_bytes" "(path: Path) -> Result<Bytes, Str>" Read
    WriteBytes "write_bytes" "(path: Path, bytes: Bytes) -> Result<Unit, Str>" Write
    FileExists "file_exists" "(path: Path) -> Bool" Read
    ListDir "list_dir" "(path: Path) -> Result<List<Str>, Str>" Read
    ToPath "to_path" "(text: Str) -> Result<Path, Str>" None
    JoinPath "join_path" "(base: Path, name: Str) -> Result<Path, Str>" None
    Setting "setting" "(name: Str) -> Option<Str>" Env
    SealedSetting "sealed_setting" "(name: Str) -> Option<Sealed>" Env
    Seal "seal" "(s: Str) -> Sealed, (b: Bytes) -> Sealed" None
    Unseal "unseal" "(s: Sealed) -> Bytes" None
    Same "same" "(a: Sealed, b: Sealed) -> Bool, (a: Bytes, b: Bytes) -> Bool" None
    Length "length" "(Str) -> Int, (Bytes) -> Int, (List<a>) -> Int, (Map<a, b>) -> Int" None
    Str "str" "(x: a) -> Str" None
    ToUpper "to_upper" "(s: Str) -> Str" None
    ToLower "to_lower" "(s: Str) -> Str" None
    Trim "trim" "(s: Str) -> Str" None
    Split "split" "(s: Str, sep: Str) -> List<Str>" None
    Join "join" "(parts: List<Str>, sep: Str) -> Str" None
    Has "has" "(s: Str, sub: Str) -> Bool, (xs: List<a>, x: a) -> Bool, (m: Map<a, b>, k: a) -> Bool" None
    StartsWith "starts_with" "(s: Str, prefix: Str) -> Bool" None
    EndsWith "ends_with" "(s: Str, suffix: Str) -> Bool" None
    Rewrite "rewrite" "(s: Str, from: Str, to: Str) -> Str" None
    Find "find" "(s: Str, sub: Str) -> Option<Int>" None
    Substring "substring" "(s: Str, start: Int, end: Int) -> Result<Str, Str>" None
    Glyphs "glyphs" "(s: Str) -> List<Str>" None
    Ord "ord" "(s: Str) -> Result<Int, Str>" None
    Glyph "glyph" "(n: Int) -> Result<Str, Str>" None
    ParseInt "parse_int" "(s: Str) -> Option<Int>" None
    ByteLength "byte_length" "(s: Str) -> Int" None
    ToBytes "to_bytes" "(s: Str) -> Bytes" None
    ToText "to_text" "(b: Bytes) -> Result<Str, Str>" None
    FromList "from_list" "(xs: List<Int>) -> Result<Bytes, Str>" None
    ToList "to_list" "(b: Bytes) -> List<Int>" None
    Hex "hex" "(b: Bytes) -> Str" None
    ParseHex "parse_hex" "(s: Str) -> Result<Bytes, Str>" None
    Base64 "base64" "(b: Bytes) -> Str" None
    ParseBase64 "parse_base64" "(s: Str) -> Result<Bytes, Str>" None
    Base64Url "base64_url" "(b: Bytes) -> Str" None
    ParseBase64Url "parse_base64_url" "(s: Str) -> Result<Bytes, Str>" None
    Sha256 "sha256" "(b: Bytes) -> Bytes" None
    KeyedSha256 "keyed_sha256" "(key: Sealed, data: Bytes) -> Bytes" None
    BitAnd "bit_and" "(a: Int, b: Int) -> Int" None
    BitOr "bit_or" "(a: Int, b: Int) -> Int" None
    BitXor "bit_xor" "(a: Int, b: Int) -> Int" None
    BitNot "bit_not" "(a: Int) -> Int" None
    ShiftLeft "shift_left" "(a: Int, n: Int) -> Int" None
    ShiftRight "shift_right" "(a: Int, n: Int) -> Int" None
    ParseFloat "parse_float" "(s: Str) -> Option<Float>" None
    Push "push" "(xs: List<a>, x: a) -> Unit" Mutates
    Pop "pop" "(xs: List<a>) -> Option<a>" Mutates
    Insert "insert" "(xs: List<a>, i: Int, x: a) -> Unit" Mutates
    Take "take" "(xs: List<a>, i: Int) -> a, (m: Map<a, b>, k: a) -> Option<b>" Mutates
    Wipe "wipe" "(xs: List<a>) -> Unit" Mutates
    Get "get" "(xs: List<a>, i: Int) -> Option<a>, (b: Bytes, i: Int) -> Option<Int>, (m: Map<a, b>, k: a) -> Option<b>" None
    Append "append" "(xs: List<a>, ys: List<a>) -> List<a>" None
    Flip "flip" "(xs: List<a>) -> List<a>" None
    Sort "sort" "(xs: List<a>) -> List<a>" None
    SortBy "sort_by" "(xs: List<a>, cmp: (a, a) -> Int) -> List<a>" None
    Range "range" "(end: Int) -> List<Int>, (start: Int, end: Int) -> List<Int>" None
    First "first" "(xs: List<a>) -> Option<a>" None
    Last "last" "(xs: List<a>) -> Option<a>" None
    Rest "rest" "(xs: List<a>) -> List<a>" None
    Segment "segment" "(xs: List<a>, start: Int, end: Int) -> Result<List<a>, Str>, (b: Bytes, start: Int, end: Int) -> Result<Bytes, Str>" None
    Sum "sum" "(xs: List<Int>) -> Int" None
    Map "map" "(xs: List<a>, f: (a) -> b) -> List<b>" None
    Filter "filter" "(xs: List<a>, f: (a) -> Bool) -> List<a>" None
    Fold "fold" "(xs: List<a>, init: b, f: (b, a) -> b) -> b" None
    Set "set" "(m: Map<a, b>, k: a, v: b) -> Unit" Mutates
    Keys "keys" "(m: Map<a, b>) -> List<a>" None
    Items "items" "(m: Map<a, b>) -> List<b>" None
    IsSome "is_some" "(o: Option<a>) -> Bool" None
    IsNone "is_none" "(o: Option<a>) -> Bool" None
    UnwrapOr "unwrap_or" "(x: Option<a> | Result<a, b>, default: a) -> a" None
    Unwrap "unwrap" "(x: Option<a> | Result<a, b>) -> a" None
    Must "must" "(x: Option<a> | Result<a, b>, msg: Str) -> a" None
    OkInner "ok_inner" "(r: Result<a, b>) -> Option<a>" None
    ErrInner "err_inner" "(r: Result<a, b>) -> Option<b>" None
    IsOk "is_ok" "(r: Result<a, b>) -> Bool" None
    IsErr "is_err" "(r: Result<a, b>) -> Bool" None
    JsonParse "json_parse" "(text: Str) -> Result<Json, Str>" None
    JsonStr "json_str" "(j: Json) -> Str" None
    JsonPretty "json_pretty" "(j: Json) -> Str" None
    JsonGet "json_get" "(j: Json, key: Str) -> Option<Json>" None
    JsonAt "json_at" "(j: Json, i: Int) -> Option<Json>" None
    JsonKind "json_kind" "(j: Json) -> Str" None
    Dekode "dekode" "(j: Json) -> Result<a, Str>" Json
    ToJson "to_json" "(x: a) -> Json" Json
    Abs "abs" "(x: Int | Float) -> Int | Float" None
    Min "min" "(a: Int, b: Int) -> Int, (a: Float, b: Float) -> Float" None
    Max "max" "(a: Int, b: Int) -> Int, (a: Float, b: Float) -> Float" None
    Sqrt "sqrt" "(x: Float) -> Float" None
    Floor "floor" "(x: Float) -> Float" None
    RoundUp "round_up" "(x: Float) -> Float" None
    Round "round" "(x: Float) -> Float" None
    ToInt "to_int" "(f: Float) -> Int" None
    ToFloat "to_float" "(i: Int) -> Float" None
    MinInt "min_int" "() -> Int" None
    MaxInt "max_int" "() -> Int" None
    TypeName "type_name" "(x: a) -> Str" None
}

impl Builtin {
    /// Its name in runes.
    pub fn name(self) -> String {
        keys_to_runes(self.keys()).unwrap_or_default()
    }
}

/// One way a built-in can be called: parameter types and result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    /// The parameter types.
    pub params: Vec<Type>,
    /// The type of the result.
    pub ret: Type,
}

/// Every built-in by its name in runes, and its signatures.
#[derive(Clone, Debug)]
pub struct Library {
    names: HashMap<String, Builtin>,
    signatures: HashMap<Builtin, Rc<Vec<Signature>>>,
}

impl Default for Library {
    fn default() -> Library {
        Library {
            names: Builtin::ALL.iter().map(|b| (b.name(), *b)).collect(),
            signatures: Builtin::ALL
                .iter()
                .map(|b| {
                    (
                        *b,
                        Rc::new(parse_signatures(b.signature()).unwrap_or_default()),
                    )
                })
                .collect(),
        }
    }
}

impl Library {
    /// The built-in with this name.
    pub fn find(&self, name: &str) -> Option<Builtin> {
        self.names.get(name).copied()
    }

    /// The ways a built-in can be called.
    pub fn signatures(&self, builtin: Builtin) -> Rc<Vec<Signature>> {
        self.signatures.get(&builtin).cloned().unwrap_or_default()
    }
}

/// Read the type column of the spec. A union in a parameter gives one signature for each
/// of its members, and a union in the result goes along with it.
pub fn parse_signatures(text: &str) -> Option<Vec<Signature>> {
    let mut reader = Reader {
        rest: text.chars().filter(|c| *c != ' ').collect::<Vec<char>>(),
        at: 0,
    };
    let mut out = Vec::new();
    loop {
        reader.eat('(')?;
        let mut params: Vec<Vec<Type>> = Vec::new();
        while !reader.next_is(')') {
            reader.skip_name();
            params.push(reader.union()?);
            if !reader.next_is(')') {
                reader.eat(',')?;
            }
        }
        reader.eat(')')?;
        reader.eat('-')?;
        reader.eat('>')?;
        let ret = reader.union()?;
        let ways = params
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(1)
            .max(ret.len());
        for way in 0..ways {
            let pick = |types: &Vec<Type>| types.get(way).or_else(|| types.last()).cloned();
            out.push(Signature {
                params: params.iter().map(pick).collect::<Option<Vec<Type>>>()?,
                ret: pick(&ret)?,
            });
        }
        if reader.done() {
            return Some(out);
        }
        reader.eat(',')?;
    }
}

struct Reader {
    rest: Vec<char>,
    at: usize,
}

impl Reader {
    fn done(&self) -> bool {
        self.at >= self.rest.len()
    }

    fn next_is(&self, c: char) -> bool {
        self.rest.get(self.at) == Some(&c)
    }

    fn eat(&mut self, c: char) -> Option<()> {
        self.next_is(c).then(|| self.at = self.at.saturating_add(1))
    }

    fn word(&mut self) -> String {
        let word: String = self
            .rest
            .iter()
            .skip(self.at)
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        self.at = self.at.saturating_add(word.len());
        word
    }

    /// `name:` before a type.
    fn skip_name(&mut self) {
        let start = self.at;
        self.word();
        if self.eat(':').is_none() {
            self.at = start;
        }
    }

    fn union(&mut self) -> Option<Vec<Type>> {
        let mut types = vec![self.ty()?];
        while self.eat('|').is_some() {
            types.push(self.ty()?);
        }
        Some(types)
    }

    fn ty(&mut self) -> Option<Type> {
        if self.eat('(').is_some() {
            let mut params = Vec::new();
            while !self.next_is(')') {
                params.push(self.ty()?);
                if !self.next_is(')') {
                    self.eat(',')?;
                }
            }
            self.eat(')')?;
            self.eat('-')?;
            self.eat('>')?;
            return Some(Type::Fn(params.into(), Rc::new(self.ty()?)));
        }
        let word = self.word();
        Some(match word.as_str() {
            "Int" => Type::Int,
            "Float" => Type::Float,
            "Bool" => Type::Bool,
            "Str" => Type::Str,
            "Unit" => Type::Unit,
            "Json" => Type::Json,
            "Bytes" => Type::Bytes,
            "Path" => Type::Path,
            "Sealed" => Type::Sealed,
            "Never" => Type::Never,
            "a" => Type::Letter(0),
            "b" => Type::Letter(1),
            "List" | "Option" => {
                self.eat('<')?;
                let arg = Rc::new(self.ty()?);
                self.eat('>')?;
                if word == "List" {
                    Type::List(arg)
                } else {
                    Type::Option(arg)
                }
            }
            "Map" | "Result" => {
                self.eat('<')?;
                let first = Rc::new(self.ty()?);
                self.eat(',')?;
                let second = Rc::new(self.ty()?);
                self.eat('>')?;
                if word == "Map" {
                    Type::Map(first, second)
                } else {
                    Type::Result(first, second)
                }
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_signature_is_read_and_every_name_is_an_identifier() {
        for b in Builtin::ALL {
            let sigs = parse_signatures(b.signature());
            assert!(sigs.is_some_and(|s| !s.is_empty()), "{}", b.keys());
            assert!(erilaz_core::runes::is_identifier(&b.name()), "{}", b.keys());
        }
        assert_eq!(Builtin::ALL.len(), 113);
        assert_eq!(Library::default().names.len(), 113);
    }

    #[test]
    fn a_union_gives_one_signature_for_each_member() {
        let abs = parse_signatures(Builtin::Abs.signature()).unwrap();
        assert_eq!(abs.len(), 2);
        assert_eq!(abs[1].params, vec![Type::Float]);
        assert_eq!(abs[1].ret, Type::Float);
        assert_eq!(
            parse_signatures(Builtin::Unwrap.signature()).unwrap().len(),
            2
        );
        assert_eq!(
            parse_signatures(Builtin::Length.signature()).unwrap().len(),
            4
        );
    }
}
