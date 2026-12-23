//! Every limit of Erilaz, with its default.
//!
//! Each is an explicit Erilaz limit: reaching one is a diagnostic, never a crash. The
//! table in `SPEC.md` section 14 is tested against this file.

/// The largest source file the lexer accepts, in bytes. E0014.
pub const MAX_SOURCE_BYTES: usize = 64 << 20;
/// How deeply the parser may nest: one level for every expression, pattern and type it
/// descends into, and for every link of a chain of operators, calls, indexes or fields.
/// Brackets and blocks count nothing by themselves. E1002.
pub const MAX_NESTING_DEPTH: u32 = 256;
/// How deeply type arguments and struct fields may nest through struct fields. E2012.
pub const MAX_TYPE_DEPTH: u32 = 128;
/// How many parts a type may have, counted as often as they stand in it. A type that
/// repeats its parts would double with every binding. E2012.
pub const MAX_TYPE_PARTS: u32 = 10_000;
/// The work budget of the exhaustiveness proof, in steps. E2016.
pub const MAX_MATCH_WORK: u64 = 1_000_000;
/// How many Erilaz calls may be nested. E3005.
pub const MAX_CALL_DEPTH: u32 = 1_000;
/// How many evaluations may be nested, calls included. E3005.
pub const MAX_EVAL_DEPTH: u32 = 10_000;
/// The largest string, and the largest rendered text, in bytes. E3006.
pub const MAX_STRING_BYTES: usize = 64 << 20;
/// The longest list. E3006.
pub const MAX_LIST_LEN: usize = 4_000_000;
/// The largest map, in entries. E3006.
pub const MAX_MAP_LEN: usize = 1_000_000;
/// How deeply `dekode` recurses into a JSON value, an `err`, and how deep a value
/// `to_json` makes, E3006.
pub const MAX_DECODE_DEPTH: u32 = 256;
/// The nesting limit of the JSON parser. An `err`.
pub const JSON_MAX_DEPTH: u32 = 128;
/// The largest JSON document, in bytes. An `err`.
pub const JSON_MAX_BYTES: usize = 16 << 20;
/// The most values in a JSON document. An `err`.
pub const JSON_MAX_NODES: usize = 1_000_000;
/// The stack of the thread that runs the pipeline, in bytes. See `host`.
pub const HOST_STACK_BYTES: usize = 64 << 20;
/// The line width of the formatter, in columns.
pub const FMT_MAX_WIDTH: usize = 100;
/// The indent of the formatter, in spaces.
pub const FMT_INDENT: usize = 4;

/// Every limit with its name and default, in the order of the spec's table.
pub const LIMITS: &[(&str, u64)] = &[
    ("max_source_bytes", MAX_SOURCE_BYTES as u64),
    ("max_nesting_depth", MAX_NESTING_DEPTH as u64),
    ("max_type_depth", MAX_TYPE_DEPTH as u64),
    ("max_type_parts", MAX_TYPE_PARTS as u64),
    ("max_match_work", MAX_MATCH_WORK),
    ("max_call_depth", MAX_CALL_DEPTH as u64),
    ("max_eval_depth", MAX_EVAL_DEPTH as u64),
    ("max_string_bytes", MAX_STRING_BYTES as u64),
    ("max_list_len", MAX_LIST_LEN as u64),
    ("max_map_len", MAX_MAP_LEN as u64),
    ("max_decode_depth", MAX_DECODE_DEPTH as u64),
    ("json_max_depth", JSON_MAX_DEPTH as u64),
    ("json_max_bytes", JSON_MAX_BYTES as u64),
    ("json_max_nodes", JSON_MAX_NODES as u64),
    ("host_stack_bytes", HOST_STACK_BYTES as u64),
    ("fmt_max_width", FMT_MAX_WIDTH as u64),
    ("fmt_indent", FMT_INDENT as u64),
];

/// The default of a named limit.
pub fn lookup(name: &str) -> Option<u64> {
    LIMITS.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}

/// A count with thousands separators, as the spec writes it: 67,108,864.
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let len = digits.len();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && len.saturating_sub(i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_sane() {
        assert!(lookup("max_call_depth").unwrap() < lookup("max_eval_depth").unwrap());
        assert!(lookup("max_type_depth").unwrap() < lookup("max_nesting_depth").unwrap());
        assert_eq!(lookup("max_nesting_depth"), Some(256));
        assert_eq!(lookup("nope"), None);
        assert_eq!(LIMITS.len(), 17);
    }

    #[test]
    fn grouped_matches_the_spec_spelling() {
        assert_eq!(grouped(67_108_864), "67,108,864");
        assert_eq!(grouped(1_000_000), "1,000,000");
        assert_eq!(grouped(256), "256");
        assert_eq!(grouped(0), "0");
    }
}
