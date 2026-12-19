//! The intermediate form of the formatter, and how it becomes text.
//!
//! A document is text, spaces and line breaks in groups. A group is first tried on one
//! line. It is broken only when that line would be too long, or when something inside it
//! must break, such as a comment that ends its line. A leading group is kinder: what must
//! break inside it does not break it, so that `laukaz x = |a| { … };` keeps its `=` on the
//! line. It is broken only when a line that holds one of its own line breaks is too long:
//! the line up to its first break, and, for a chain whose operand brings a break of its
//! own, the line its operators stand on below. The decision depends on nothing but the
//! document and the columns written so far, so a document is always rendered to the same
//! text.
//!
//! Width is counted in the rune form, in both modes of the formatter: a piece carries the
//! number of columns its rune spelling takes, also when ASCII is written.

use std::collections::HashMap;
/// How line breaks are written inside the group they belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// The group fits on its line: line breaks are spaces, or nothing.
    Flat,
    /// The group is broken: line breaks are new lines.
    Broken,
}

/// A run of text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    /// What is written.
    pub text: String,
    /// How many columns the rune form of it takes up.
    pub cols: usize,
    /// Does it run over more than one line? Such a piece ends the line it is on.
    pub multiline: bool,
    /// Is it a comment? One after which the line ends takes no room.
    pub comment: bool,
}

impl Piece {
    fn make(text: String, cols: usize) -> Piece {
        let multiline = text.contains('\n');
        Piece {
            text,
            cols,
            multiline,
            comment: false,
        }
    }

    /// A comment.
    pub fn comment(text: impl Into<String>) -> Piece {
        let mut piece = Piece::new(text);
        piece.comment = true;
        piece
    }

    /// A piece whose width is the number of code points on its last line.
    pub fn new(text: impl Into<String>) -> Piece {
        let text = text.into();
        let cols = match text.rfind('\n') {
            Some(at) => text
                .get(at.saturating_add(1)..)
                .map_or(0, |last| last.chars().count()),
            None => text.chars().count(),
        };
        Piece::make(text, cols)
    }

    /// A piece whose rune form is `cols` columns wide, which may not be its own width.
    pub fn wide(text: impl Into<String>, cols: usize) -> Piece {
        Piece::make(text.into(), cols)
    }

    /// The fixed text of an operator or a delimiter.
    pub fn fixed(text: &'static str) -> Piece {
        Piece::make(text.to_string(), text.chars().count())
    }
}

/// The document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Doc {
    /// Nothing at all.
    Nothing,
    Text(Piece),
    Space,
    /// A line break that is a space when its group is flat.
    Line,
    /// A line break that is nothing when its group is flat.
    SoftLine,
    /// Two spaces before a comment that trails a line, one after an opening bracket,
    /// and nothing at the start of a line.
    Gap,
    /// At least this many line breaks, whatever the mode. Two keeps one blank line.
    Newlines(u8),
    Concat(Vec<Doc>),
    /// Tried on one line first, and broken whole when one line is impossible.
    Group(Box<Doc>),
    /// Tried on one line first, and broken only when a line that holds one of its own
    /// line breaks is too long: the line up to its first break, or one below it.
    Lead(Box<Doc>),
    /// What is inside starts `n` columns further right after each of its line breaks.
    Nest(usize, Box<Doc>),
    /// Like [`Doc::Nest`], but only when the leading group around it is broken. A value
    /// under `=` that stays on its line brings its own lines at the indentation it had.
    NestIfBroken(usize, Box<Doc>),
    /// A closing bracket, a comma or a `;`: written right after what is there, without
    /// the space before it.
    Close(Box<Doc>),
    /// A `,` that is written only when its group is broken.
    TrailingComma,
}

impl Doc {
    /// Nothing at all.
    pub fn nothing() -> Doc {
        Doc::Nothing
    }

    /// A piece of text.
    pub fn text(text: impl Into<String>) -> Doc {
        Doc::Text(Piece::new(text))
    }

    /// An operator or a delimiter.
    pub fn fixed(text: &'static str) -> Doc {
        Doc::Text(Piece::fixed(text))
    }

    /// A comment. After it its line may end: then it takes no room.
    pub fn comment(text: impl Into<String>) -> Doc {
        Doc::Text(Piece::comment(text))
    }

    pub fn space() -> Doc {
        Doc::Space
    }

    pub fn line() -> Doc {
        Doc::Line
    }

    pub fn soft_line() -> Doc {
        Doc::SoftLine
    }

    pub fn gap() -> Doc {
        Doc::Gap
    }

    /// At least one line break, or two, which keeps one blank line. A larger number is
    /// two: at most one blank line is kept.
    pub fn newlines(n: u8) -> Doc {
        Doc::Newlines(n.clamp(1, 2))
    }

    pub fn concat(parts: Vec<Doc>) -> Doc {
        let mut parts = parts;
        match parts.len() {
            0 => Doc::Nothing,
            1 => parts.pop().unwrap_or(Doc::Nothing),
            _ => Doc::Concat(parts),
        }
    }

    /// The parts on one line when they fit, else broken at their line breaks.
    pub fn group(parts: Vec<Doc>) -> Doc {
        Doc::Group(Box::new(Doc::concat(parts)))
    }

    /// Like [`Doc::group`], but what must break inside it does not break the rest.
    pub fn lead(parts: Vec<Doc>) -> Doc {
        Doc::Lead(Box::new(Doc::concat(parts)))
    }

    pub fn nest(n: usize, parts: Vec<Doc>) -> Doc {
        Doc::Nest(n, Box::new(Doc::concat(parts)))
    }

    /// An indentation that applies only when the leading group around it is broken.
    pub fn nest_if_broken(n: usize, parts: Vec<Doc>) -> Doc {
        Doc::NestIfBroken(n, Box::new(Doc::concat(parts)))
    }

    /// A closing bracket or the like, tight against what precedes it.
    pub fn close(doc: Doc) -> Doc {
        Doc::Close(Box::new(doc))
    }

    pub fn trailing_comma() -> Doc {
        Doc::TrailingComma
    }
}

/// The next item that is neither nothing nor a list of items still folded. What is
/// unfolded on the way is held in `pending`: the items not yet looked at are not copied.
fn significant<'a>(
    probe: &mut &[Item<'a>],
    stack: &[Item<'a>],
    next: &mut usize,
    pending: &mut Vec<Item<'a>>,
) -> Option<Item<'a>> {
    loop {
        let item = if let Some(item) = pending.pop() {
            item
        } else if let Some((last, rest)) = probe.split_last() {
            *probe = rest;
            *last
        } else {
            let at = next.checked_sub(1)?;
            *next = at;
            *stack.get(at)?
        };
        match item.doc {
            Doc::Nothing => {}
            Doc::Concat(parts) => {
                for part in parts.iter().rev() {
                    pending.push(Item {
                        doc: part,
                        indent: item.indent,
                        mode: item.mode,
                        direct: item.direct,
                    });
                }
            }
            _ => return Some(item),
        }
    }
}

/// Is the line at its end here, with at most a comment still to come, after which there
/// is a line break or nothing at all? Such a comment takes no room. A line break that a
/// group inside takes right after the comment is one: the comment ends the line as
/// written, and the next formatting finds it there, ending the line.
fn the_line_ends(probe: &[Item], stack: &[Item], next: usize) -> bool {
    let mut probe = probe;
    let mut next = next;
    let mut pending = Vec::new();
    let is_comment = |item: Option<Item>| matches!(item, Some(Item { doc: Doc::Text(piece), .. }) if piece.comment);
    let first = significant(&mut probe, stack, &mut next, &mut pending);
    match first {
        // the end of the document
        None => return true,
        Some(Item {
            doc: Doc::Text(piece),
            ..
        }) if piece.comment => {}
        // the gap before a comment
        Some(Item { doc: Doc::Gap, .. }) => {
            if !is_comment(significant(&mut probe, stack, &mut next, &mut pending)) {
                return false;
            }
        }
        Some(_) => return false,
    }
    // after the comment: a line break, or nothing at all
    matches!(
        significant(&mut probe, stack, &mut next, &mut pending),
        None | Some(Item {
            doc: Doc::Newlines(_),
            ..
        }) | Some(Item {
            doc: Doc::Line | Doc::SoftLine,
            mode: Mode::Broken,
            ..
        })
    )
}

/// The output under construction.
#[derive(Default)]
struct Out {
    text: String,
    /// Columns written on the current line.
    col: usize,
    /// Line breaks written since the last text. 0 means: in the middle of a line.
    fresh: u8,
    /// The indentation to write before the next text.
    pending: usize,
    /// The spaces the line ends with. They are not written again, and a line break takes
    /// them back.
    spaces: u8,
    /// Does what comes before those spaces end with an opening bracket? A comment that
    /// follows one needs no wide gap.
    bracket: bool,
}

impl Out {
    fn flush(&mut self) {
        if self.fresh > 0 {
            for _ in 0..self.pending {
                self.text.push(' ');
            }
            self.col = self.pending;
            self.fresh = 0;
        }
    }

    /// Write text that adds `cols` to the line.
    fn raw(&mut self, text: &str, cols: usize) {
        self.spaces = 0;
        self.flush();
        self.text.push_str(text);
        self.col = self.col.saturating_add(cols);
        self.bracket = text.ends_with(['(', '[', '{']);
    }

    fn piece(&mut self, piece: &Piece) {
        self.spaces = 0;
        self.flush();
        self.text.push_str(&piece.text);
        let end = piece.text.trim_end_matches(' ');
        if !end.is_empty() {
            self.bracket = end.ends_with(['(', '[', '{']);
        }
        if piece.multiline {
            // the piece brought its own line breaks: only its last line is on this one
            self.col = piece.cols;
            if piece.text.ends_with('\n') {
                self.col = 0;
                self.pending = 0;
                self.fresh = 1;
            }
        } else {
            self.col = self.col.saturating_add(piece.cols);
        }
    }

    /// Take back the spaces the line ends with.
    fn tight(&mut self) {
        for _ in 0..self.spaces {
            self.text.pop();
            self.col = self.col.saturating_sub(1);
        }
        self.spaces = 0;
    }

    /// A comma at the end of a broken line, after its last item.
    fn comma(&mut self) {
        self.tight();
        let col = self.col.saturating_add(1);
        self.raw(",", col);
    }

    /// One space before what comes: never two.
    fn space(&mut self) {
        if self.spaces > 0 {
            return;
        }
        self.flush();
        self.text.push(' ');
        self.col = self.col.saturating_add(1);
        self.spaces = 1;
    }

    /// Two spaces before a comment that trails a line, one right after an opening
    /// bracket, and none at the start of a line.
    fn gap(&mut self) {
        if self.fresh > 0 || self.text.is_empty() {
            return;
        }
        let want = if self.bracket { 1 } else { 2 };
        for _ in self.spaces..want {
            self.text.push(' ');
            self.col = self.col.saturating_add(1);
        }
        self.spaces = self.spaces.max(want);
    }

    fn newlines(&mut self, n: u8, indent: usize) {
        if self.text.is_empty() {
            // nothing is written yet: no blank line at the start of a file
            self.fresh = n;
            self.pending = indent;
            return;
        }
        for _ in 0..self.spaces {
            self.text.pop();
            self.col = self.col.saturating_sub(1);
        }
        self.spaces = 0;
        while self.fresh < n {
            self.text.push('\n');
            self.fresh = self.fresh.saturating_add(1);
        }
        self.pending = indent;
        self.col = 0;
    }
}

/// The verdicts of the groups measured inside one measurement: by the group, the state
/// it is met in, and whether only the line up to its first break counts.
type Memo = HashMap<(usize, usize, usize, usize, bool, bool, usize), bool>;

/// One document waiting to be written, with where its lines start and how it breaks.
#[derive(Clone, Copy)]
struct Item<'a> {
    doc: &'a Doc,
    indent: usize,
    mode: Mode,
    /// In a measurement: is it a part of the group measured itself, and of no group
    /// inside it? The line breaks of such parts are the group's own. Unused in the
    /// rendering.
    direct: bool,
}

/// Write the document into lines of at most `width` columns.
pub(crate) fn render(doc: &Doc, width: usize) -> String {
    let mut out = Out::default();
    // the verdicts of the groups inside the group being measured
    let mut memo: Memo = HashMap::new();
    memo.reserve(64);
    let mut stack: Vec<Item> = vec![Item {
        doc,
        indent: 0,
        mode: Mode::Broken,
        direct: false,
    }];
    while let Some(item) = stack.pop() {
        match item.doc {
            Doc::Nothing => {}
            Doc::Text(piece) => out.piece(piece),
            Doc::Space => out.space(),
            Doc::Gap => out.gap(),
            Doc::Line | Doc::SoftLine => match item.mode {
                Mode::Flat => {
                    if *item.doc == Doc::Line {
                        out.space();
                    }
                }
                Mode::Broken => out.newlines(1, item.indent),
            },
            Doc::Newlines(n) => out.newlines(*n, item.indent),
            Doc::TrailingComma => {
                if item.mode == Mode::Broken {
                    out.comma();
                }
            }
            Doc::Close(inner) => {
                out.tight();
                stack.push(Item {
                    doc: inner,
                    indent: item.indent,
                    mode: item.mode,
                    direct: false,
                });
            }
            Doc::Concat(parts) => {
                for part in parts.iter().rev() {
                    stack.push(Item {
                        doc: part,
                        indent: item.indent,
                        mode: item.mode,
                        direct: false,
                    });
                }
            }
            Doc::Nest(n, inner) => stack.push(Item {
                doc: inner,
                indent: item.indent.saturating_add(*n),
                mode: item.mode,
                direct: false,
            }),
            Doc::NestIfBroken(n, inner) => stack.push(Item {
                doc: inner,
                indent: match item.mode {
                    Mode::Broken => item.indent.saturating_add(*n),
                    Mode::Flat => item.indent,
                },
                mode: item.mode,
                direct: false,
            }),
            Doc::Group(inner) => {
                // the verdicts cached belong to one line only
                memo.clear();
                let mode = if fits(&out, &stack, inner, item.indent, width, false, &mut memo) {
                    Mode::Flat
                } else {
                    Mode::Broken
                };
                stack.push(Item {
                    doc: inner,
                    indent: item.indent,
                    mode,
                    direct: false,
                });
            }
            Doc::Lead(inner) => {
                // only the length of the line up to the first break decides
                memo.clear();
                let mode = if fits(&out, &stack, inner, item.indent, width, true, &mut memo) {
                    Mode::Flat
                } else {
                    Mode::Broken
                };
                stack.push(Item {
                    doc: inner,
                    indent: item.indent,
                    mode,
                    direct: false,
                });
            }
        }
    }
    out.text
}

/// Can the group be written on one line from here?
///
/// It cannot when something inside it must break the line: a text that runs over more
/// than one line, or a line break that is still to be written. A line break that is
/// written already, because the group begins at the start of a fresh line, is no break:
/// a comment that opens the line of the group does not break the group. Nor can it when
/// the line would be too long, counted with what follows the group on its line. What
/// follows is read from the stack in the order it will be written, in the mode each part
/// already has, up to the end of the line.
///
/// A gap counts for two columns, which is one more than it is after an opening bracket:
/// at the edge of the width a line may break for that column. Neither a gap nor a space
/// makes a line too long by itself. The line may end with it, by a break that a group
/// further on brings, and then it is not written: what is written after it decides. A
/// space that decided broke a line once and not the next time, when the same break was
/// found written down.
///
/// A comment that ends its line takes no room: the measurement stops before it, and the
/// line is as long as the comment makes it. Such a comment can be neither moved nor
/// broken, and which token it leads changes from one formatting to the next; were it
/// counted, a line would break for it once and not the next time. The last comment of a
/// file, with nothing after it, ends its line the same way.
///
/// A leading group (`to_first_break`) is not broken by what must break inside it. It is
/// measured up to its first break, and that line decides as the line of any group does.
/// A break that comes before any code of the group is on the line, as the line break
/// before a comment that opens its line, is not that break: the line of the group begins
/// after it, at the indentation.
///
/// When line breaks of the group itself are still to come after that first break, as the
/// operators of a chain whose first operand brings a break of its own, the measurement
/// goes on over the lines below, to the end of the last line the group has a part on. A
/// line that holds one of the group's own breaks and is too long breaks the group, as
/// the first one does: else such a line would never be broken, however long. A line that
/// holds none of them decides nothing, since no break of the group would shorten it.
/// A comment that ends one of those lines takes no room on it, as at the end of any
/// line: whether it stood there in the source, or the token after it went below it in
/// this formatting, the two are measured alike.
///
/// A group inside is measured the same way, from where it stands, so that the
/// measurement says exactly what the rendering will do.
fn fits(
    out: &Out,
    stack: &[Item],
    group: &Doc,
    indent: usize,
    width: usize,
    to_first_break: bool,
    memo: &mut Memo,
) -> bool {
    let mut col = if out.fresh > 0 { out.pending } else { out.col };
    // the output as the rendering has it now, and as it would go on: the line breaks
    // written on this line, the spaces the line ends with, and whether an opening bracket
    // precedes them. The measurement writes the line in the eye of the probe as the
    // rendering will write it, or it decides on a line that is never written.
    let mut fresh = out.fresh;
    let mut spaces = out.spaces;
    let mut bracket = out.bracket;
    let mut probe: Vec<Item> = vec![Item {
        doc: group,
        indent,
        mode: Mode::Flat,
        direct: true,
    }];
    let mut next = stack.len();
    // while the items come from the group itself, a break that is written is the group's
    let mut own = !to_first_break;
    // is any code of the group on the line yet? A break before any of it is does not
    // end the line of a leading group: the line begins after it.
    let mut written = false;
    // is the group over, and what follows it being read?
    let mut past = false;
    // A leading group measured past its first break: is the line measured one below the
    // first, does one of the group's own line breaks stand on it, and is it too long
    // already, before any of them is met?
    let mut below = false;
    let mut breaks_here = false;
    let mut too_long = false;
    // no line break of the group itself is left in what remains of it: once so, always
    let mut none_ahead = !to_first_break;
    // The line measured ends with a comment that is still to come, and the measurement
    // goes on below it. Such a comment takes no room, as at the end of any line: the gap
    // or the space before it found it ending the line, and the comment itself cannot.
    let mut comment_ends_the_line = false;
    loop {
        let (item, from_stack) = if let Some(item) = probe.pop() {
            (item, false)
        } else if let Some(at) = next.checked_sub(1) {
            next = at;
            match stack.get(at).copied() {
                Some(item) => (item, true),
                None => break,
            }
        } else {
            break;
        };
        if from_stack {
            own = false;
            past = true;
        }
        let mode = item.mode;
        // one of the line breaks of the group itself, were it this
        let direct = item.direct && !past;
        // is something written by this item? Only that can make the line too long
        let mut text = false;
        // Where a line ends after code of the group: does the measurement of a leading
        // group go on below? It does while the group is not over and has a line break
        // of its own still to come.
        let mut goes_on = |probe: &[Item]| -> bool {
            if none_ahead || past {
                return false;
            }
            if own_break_ahead(probe) {
                true
            } else {
                none_ahead = true;
                false
            }
        };
        match item.doc {
            Doc::Nothing => {}
            Doc::Text(piece) => {
                if piece.comment && comment_ends_the_line {
                    comment_ends_the_line = false;
                    continue;
                }
                if piece.multiline || (piece.comment && the_line_ends(&probe, stack, next)) {
                    // inside the group: a break. After it: the end of the line measured
                    if !own && !written {
                        continue;
                    }
                    if goes_on(&probe) {
                        // A comment that ends its line takes no room, and the break
                        // after it begins the next line. A text over several lines
                        // leaves its last line on the one measured next.
                        if piece.multiline {
                            below = true;
                            breaks_here = false;
                            too_long = false;
                            col = piece.cols;
                            fresh = 0;
                            if piece.text.ends_with('\n') {
                                col = 0;
                                fresh = 1;
                            }
                            spaces = 0;
                        }
                        continue;
                    }
                    return !own;
                }
                col = col.saturating_add(piece.cols);
                text = true;
                fresh = 0;
                spaces = 0;
                let end = piece.text.trim_end_matches(' ');
                if !end.is_empty() {
                    bracket = end.ends_with(['(', '[', '{']);
                }
                // a comment is no code: it does not begin the line of the group
                if !piece.comment {
                    written = true;
                }
            }
            // on one line both are a space, and never two. A space is one in a group
            // that is broken too: only a line breaks there.
            Doc::Space | Doc::Line => {
                if matches!(item.doc, Doc::Line) && mode == Mode::Broken {
                    // a line broken by a group inside, before any code of a leading group
                    // is on the line: not the break of the group. Its line begins after
                    // it, at the indentation of the break
                    if !own && !written {
                        col = item.indent;
                        fresh = 1;
                        spaces = 0;
                        continue;
                    }
                    if goes_on(&probe) {
                        below = true;
                        breaks_here = false;
                        too_long = false;
                        col = item.indent;
                        fresh = 1;
                        spaces = 0;
                        continue;
                    }
                    return !own;
                }
                if the_line_ends(&probe, stack, next) {
                    if !own && !written {
                        continue;
                    }
                    if goes_on(&probe) {
                        // not written: the comment and its break come next
                        comment_ends_the_line = true;
                        continue;
                    }
                    return !own;
                }
                // one of the group's own breaks, on a line below its first: the line is
                // the group's to shorten, and it is too long already
                if matches!(item.doc, Doc::Line) && direct && below {
                    if too_long {
                        return false;
                    }
                    breaks_here = true;
                }
                if spaces == 0 {
                    col = col.saturating_add(1);
                    spaces = 1;
                }
                fresh = 0;
            }
            Doc::SoftLine => {
                if mode == Mode::Broken {
                    if written && goes_on(&probe) {
                        below = true;
                        breaks_here = false;
                        too_long = false;
                        col = item.indent;
                        fresh = 1;
                        spaces = 0;
                        continue;
                    }
                    return !own;
                }
                if direct && below {
                    if too_long {
                        return false;
                    }
                    breaks_here = true;
                }
            }
            Doc::Gap => {
                // A comment that ends the line ends the measurement with the break after
                // it, but not before any code of a leading group is on the line: there
                // the comment is not skipped with the break, it is counted as it is
                // written, with the gap. Does it not fit, the group breaks before it,
                // and the comment goes to the line below with what follows it after it.
                if the_line_ends(&probe, stack, next) && (own || written) {
                    if goes_on(&probe) {
                        // not written into the measure: the comment and its break follow
                        comment_ends_the_line = true;
                        continue;
                    }
                    return !own;
                }
                // none at the start of a line, one after an opening bracket, two before
                // a comment, and never more than the line ends with already
                if fresh == 0 {
                    let want = if bracket { 1 } else { 2 };
                    for _ in spaces..want {
                        col = col.saturating_add(1);
                    }
                    spaces = spaces.max(want);
                }
            }
            Doc::Newlines(n) => {
                // written already when the line is as fresh as this: else a break
                if fresh >= *n {
                    // nothing
                } else if !own && !written {
                    // before any code of a leading group: not its break. Its line begins
                    // after it, at the indentation
                    col = indent;
                    fresh = *n;
                    spaces = 0;
                } else if goes_on(&probe) {
                    below = true;
                    breaks_here = false;
                    too_long = false;
                    col = item.indent;
                    fresh = *n;
                    spaces = 0;
                } else {
                    return !own;
                }
            }
            // the comma takes back the spaces the line ends with
            Doc::TrailingComma => {
                if mode == Mode::Broken {
                    col = col.saturating_sub(usize::from(spaces)).saturating_add(1);
                    text = true;
                    spaces = 0;
                    bracket = false;
                }
            }
            // a closer is tight against what precedes it
            Doc::Close(inner) | Doc::NestIfBroken(_, inner) => {
                if matches!(item.doc, Doc::Close(_)) {
                    col = col.saturating_sub(usize::from(spaces));
                    spaces = 0;
                }
                probe.push(Item {
                    doc: inner,
                    indent: item.indent,
                    mode,
                    direct: item.direct,
                })
            }
            Doc::Concat(parts) => {
                for part in parts.iter().rev() {
                    probe.push(Item {
                        doc: part,
                        indent: item.indent,
                        mode,
                        direct: item.direct,
                    });
                }
            }
            Doc::Nest(n, inner) => probe.push(Item {
                doc: inner,
                indent: item.indent.saturating_add(*n),
                mode,
                direct: item.direct,
            }),
            // a group inside is tried as it will be when it is written: by the same
            // measurement, from here, with what follows it
            Doc::Group(inner) | Doc::Lead(inner) => {
                let here = Out {
                    col,
                    fresh,
                    pending: col,
                    spaces,
                    bracket,
                    ..Out::default()
                };
                // what follows the group: first what is left of the list it is in, then
                // what is left of the lists around it, taken from the end in turn
                let mut rest: Vec<Item> = stack.get(..next).unwrap_or(&[]).to_vec();
                rest.extend_from_slice(&probe);
                let leading = matches!(item.doc, Doc::Lead(_));
                // within one measurement a group met twice in the same state has the
                // same verdict: what follows it is the same line each time
                let key = (
                    std::ptr::from_ref(item.doc) as usize,
                    col,
                    usize::from(fresh),
                    usize::from(spaces),
                    bracket,
                    leading,
                    item.indent,
                );
                let flat = match memo.get(&key) {
                    Some(flat) => *flat,
                    None => {
                        let flat = fits(&here, &rest, inner, item.indent, width, leading, memo);
                        memo.insert(key, flat);
                        flat
                    }
                };
                // the line breaks inside are that group's, not those of the one measured
                probe.push(Item {
                    doc: inner,
                    indent: item.indent,
                    mode: if flat { Mode::Flat } else { Mode::Broken },
                    direct: false,
                });
            }
        }
        // A line is too long when something is written past the width. A space or a gap
        // may stand there: the line may end with it, and then it is not written. Whether
        // the line ends there is not always known where the space is met, since a group
        // after it may bring the break; so a space never decides, and what is written
        // after it on the line does.
        if text && col > width {
            // The first line of the group decides at once. A line below it decides only
            // when one of the group's own breaks stands on it: here, or further on.
            if !below || breaks_here {
                return false;
            }
            too_long = true;
        }
    }
    true
}

/// Is a line break of the group itself still to come in what is left of it? `probe`
/// holds what is left, the next part last. The breaks inside a group within it are that
/// group's own and do not count.
fn own_break_ahead(probe: &[Item]) -> bool {
    let mut left: Vec<&Doc> = probe
        .iter()
        .filter(|item| item.direct)
        .map(|item| item.doc)
        .collect();
    while let Some(doc) = left.pop() {
        match doc {
            Doc::Line | Doc::SoftLine => return true,
            Doc::Concat(parts) => left.extend(parts.iter()),
            Doc::Nest(_, inner) | Doc::NestIfBroken(_, inner) | Doc::Close(inner) => {
                left.push(inner);
            }
            Doc::Nothing
            | Doc::Text(_)
            | Doc::Space
            | Doc::Gap
            | Doc::Newlines(_)
            | Doc::Group(_)
            | Doc::Lead(_)
            | Doc::TrailingComma => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(doc: &Doc, width: usize) -> String {
        render(doc, width)
    }

    /// A list for these tests: one line when it fits, else one item per line.
    fn list(open: &'static str, items: Vec<Doc>, close: &'static str) -> Doc {
        let mut parts = vec![Doc::fixed(open)];
        if !items.is_empty() {
            let mut inner = vec![Doc::soft_line()];
            for (i, item) in items.into_iter().enumerate() {
                if i > 0 {
                    inner.push(Doc::fixed(","));
                    inner.push(Doc::line());
                }
                inner.push(item);
            }
            inner.push(Doc::trailing_comma());
            parts.push(Doc::nest(4, inner));
            parts.push(Doc::soft_line());
        }
        parts.push(Doc::fixed(close));
        Doc::group(parts)
    }

    #[test]
    fn a_group_fits_or_breaks() {
        let call = Doc::group(vec![
            Doc::text("f"),
            list("(", vec![Doc::text("aa"), Doc::text("bb")], ")"),
        ]);
        assert_eq!(at(&call, 20), "f(aa, bb)");
        assert_eq!(at(&call, 8), "f(\n    aa,\n    bb,\n)");
        // the closing bracket returns to the column of the call, and what follows counts
        let doc = Doc::concat(vec![Doc::text("xxx "), call, Doc::text(";")]);
        assert_eq!(at(&doc, 14), "xxx f(aa, bb);");
        assert_eq!(at(&doc, 10), "xxx f(\n    aa,\n    bb,\n);");
    }

    #[test]
    fn what_follows_the_group_counts() {
        // the group is short, but the `;` after it does not fit
        let doc = Doc::concat(vec![
            Doc::group(vec![Doc::text("aaaa"), Doc::soft_line(), Doc::text("bb")]),
            Doc::text(";"),
        ]);
        assert_eq!(at(&doc, 7), "aaaabb;");
        assert_eq!(at(&doc, 6), "aaaa\nbb;");
    }

    #[test]
    fn the_end_of_the_line_stops_the_measurement() {
        let doc = Doc::concat(vec![
            Doc::group(vec![Doc::text("aaaa"), Doc::soft_line(), Doc::text("bbbb")]),
            Doc::text("cccccc"),
            Doc::newlines(1),
            Doc::group(vec![Doc::text("d"), Doc::soft_line(), Doc::text("e")]),
        ]);
        // with the group on one line the first line has 14 columns: it breaks, and then
        // has exactly 10
        assert_eq!(at(&doc, 10), "aaaa\nbbbbcccccc\nde");
        assert_eq!(at(&doc, 14), "aaaabbbbcccccc\nde");
    }

    #[test]
    fn nesting_indents_the_lines_inside() {
        let doc = Doc::nest(4, vec![Doc::text("a"), Doc::newlines(1), Doc::text("b")]);
        assert_eq!(at(&doc, 80), "a\n    b");
        let doc = Doc::nest(
            4,
            vec![
                Doc::nest(2, vec![Doc::text("a"), Doc::newlines(1), Doc::text("b")]),
                Doc::newlines(1),
                Doc::text("c"),
            ],
        );
        assert_eq!(at(&doc, 80), "a\n      b\n    c");
    }

    #[test]
    fn blank_lines_are_explicit_and_capped() {
        let doc = Doc::concat(vec![
            Doc::text("a"),
            Doc::newlines(2),
            Doc::newlines(1),
            Doc::text("b"),
            Doc::newlines(1),
            Doc::newlines(2),
            Doc::text("c"),
            Doc::newlines(3),
            Doc::text("d"),
        ]);
        // three line breaks asked for: one blank line kept
        assert_eq!(at(&doc, 80), "a\n\nb\n\nc\n\nd");
        // no blank line at the start
        let doc = Doc::concat(vec![Doc::newlines(2), Doc::text("a")]);
        assert_eq!(at(&doc, 80), "a");
    }

    #[test]
    fn a_break_inside_a_group_makes_it_break() {
        let doc = Doc::group(vec![
            Doc::text("x"),
            Doc::newlines(1),
            Doc::text("y"),
            Doc::group(vec![Doc::text("a"), Doc::line(), Doc::text("b")]),
        ]);
        assert_eq!(at(&doc, 80), "x\nya b");
    }

    #[test]
    fn a_space_before_a_break_is_not_written() {
        let doc = Doc::concat(vec![
            Doc::text("x ="),
            Doc::space(),
            Doc::newlines(1),
            Doc::text("# c"),
            Doc::newlines(1),
            Doc::text("1"),
        ]);
        assert_eq!(at(&doc, 80), "x =\n# c\n1");
    }

    #[test]
    fn a_gap_is_two_spaces_or_nothing() {
        let doc = Doc::concat(vec![Doc::text("a"), Doc::gap(), Doc::text("# c")]);
        assert_eq!(at(&doc, 80), "a  # c");
        let doc = Doc::concat(vec![
            Doc::text("a"),
            Doc::newlines(1),
            Doc::gap(),
            Doc::text("# c"),
        ]);
        assert_eq!(at(&doc, 80), "a\n# c");
        // nothing is written yet: no gap either
        let doc = Doc::concat(vec![
            Doc::gap(),
            Doc::text("# c"),
            Doc::newlines(1),
            Doc::text("a"),
        ]);
        assert_eq!(at(&doc, 80), "# c\na");
        // a space that is there already is not written again: the gap completes it
        let doc = Doc::concat(vec![
            Doc::text("x ="),
            Doc::space(),
            Doc::gap(),
            Doc::text("# c"),
            Doc::space(),
            Doc::text("1"),
        ]);
        assert_eq!(at(&doc, 80), "x =  # c 1");
        // after an opening bracket the gap is one space
        let doc = Doc::concat(vec![
            Doc::text("("),
            Doc::gap(),
            Doc::text("# c"),
            Doc::text(")"),
        ]);
        assert_eq!(at(&doc, 80), "( # c)");
        // two spaces asked for in a row are one
        let doc = Doc::concat(vec![
            Doc::text("a"),
            Doc::space(),
            Doc::space(),
            Doc::text("b"),
        ]);
        assert_eq!(at(&doc, 80), "a b");
        // a gap before a line break leaves no space behind
        let doc = Doc::concat(vec![
            Doc::text("a"),
            Doc::space(),
            Doc::newlines(1),
            Doc::text("b"),
        ]);
        assert_eq!(at(&doc, 80), "a\nb");
    }

    #[test]
    fn a_leading_group_is_broken_by_width_only() {
        // the body brings its own line breaks, which do not break the `=`
        let body = Doc::concat(vec![Doc::text("{"), Doc::newlines(1), Doc::text("}")]);
        let doc = Doc::concat(vec![
            Doc::text("x ="),
            Doc::lead(vec![Doc::line(), body, Doc::text(";")]),
        ]);
        assert_eq!(at(&doc, 80), "x = {\n};");
        // the first line is too long: the group breaks
        let doc = Doc::concat(vec![
            Doc::text("xxxxx ="),
            Doc::lead(vec![Doc::nest(
                4,
                vec![Doc::line(), Doc::text("yyyyy"), Doc::text(";")],
            )]),
        ]);
        assert_eq!(at(&doc, 14), "xxxxx = yyyyy;");
        assert_eq!(at(&doc, 13), "xxxxx =\n    yyyyy;");
        // what follows on the line counts
        let doc = Doc::concat(vec![
            Doc::text("x ="),
            Doc::lead(vec![Doc::line(), Doc::text("yyyy")]),
            Doc::text("yy;"),
        ]);
        // eleven columns: it fits at eleven and not at ten
        assert_eq!(at(&doc, 11), "x = yyyyyy;");
        assert_eq!(at(&doc, 10), "x =\nyyyyyy;");
    }

    #[test]
    fn a_lead_inside_a_lead_is_measured_from_the_line_it_begins_on() {
        // A comment after the operator of a chain ends the line of the operator, or opens
        // the line of the operand. The code after it is a lead of its own, and it is
        // measured from the line it is written on, not as a continuation of the line
        // before the comment: the two are broken alike.
        let trailing = Doc::concat(vec![Doc::gap(), Doc::comment("# c"), Doc::newlines(1)]);
        let opening = Doc::concat(vec![
            Doc::newlines(1),
            Doc::comment("# c"),
            Doc::newlines(1),
        ]);
        let chain = |comment: Doc| {
            Doc::lead(vec![
                Doc::text("aaaa"),
                Doc::nest(
                    4,
                    vec![
                        Doc::space(),
                        Doc::text("||"),
                        Doc::line(),
                        comment,
                        Doc::lead(vec![
                            Doc::text("bbbb"),
                            Doc::space(),
                            Doc::text("||"),
                            Doc::line(),
                            Doc::text("cccc"),
                        ]),
                    ],
                ),
            ])
        };
        // `bbbb || cccc` takes the line the comment leaves up to the sixteenth column
        assert_eq!(
            at(&chain(trailing.clone()), 16),
            "aaaa ||  # c\n    bbbb || cccc"
        );
        assert_eq!(
            at(&chain(trailing), 15),
            "aaaa ||  # c\n    bbbb ||\n    cccc"
        );
        assert_eq!(
            at(&chain(opening.clone()), 16),
            "aaaa ||\n    # c\n    bbbb || cccc"
        );
        assert_eq!(
            at(&chain(opening), 15),
            "aaaa ||\n    # c\n    bbbb ||\n    cccc"
        );
        // what comes after a lead inside is measured on. The line of the operator is too
        // long with the code that follows the comment, and the outer lead breaks with it
        let doc = Doc::lead(vec![
            Doc::text("aaaa"),
            Doc::nest(
                4,
                vec![
                    Doc::space(),
                    Doc::text("||"),
                    Doc::line(),
                    Doc::concat(vec![Doc::gap(), Doc::comment("/* c */"), Doc::space()]),
                    Doc::lead(vec![
                        Doc::text("bbbbbbbbbb"),
                        Doc::space(),
                        Doc::text("||"),
                        Doc::line(),
                        Doc::text("cccc"),
                    ]),
                ],
            ),
        ]);
        // `aaaa ||  /* c */ bbbbbbbbbb || cccc` is thirty-five columns
        assert_eq!(at(&doc, 35), "aaaa ||  /* c */ bbbbbbbbbb || cccc");
        // only the code after the comment does not fit: it breaks, the first line stands
        assert_eq!(at(&doc, 34), "aaaa ||  /* c */ bbbbbbbbbb ||\n    cccc");
        // the first line does not fit either, with the comment in the middle of it
        assert_eq!(at(&doc, 29), "aaaa ||\n    /* c */ bbbbbbbbbb ||\n    cccc");
    }

    #[test]
    fn the_operand_after_a_commented_operator_is_measured_from_its_line() {
        // A comment before an operator of a chain goes to the line below only with the
        // operator. There the operand is measured again, from that line: it stands after
        // the operator when the three fit on it, and goes to the line below when they do
        // not. Found on that line again, with the operator after it, the comment is
        // written the same way: the operand is a lead of its own, and not a line of the
        // lead around the comment, which breaks whole when it breaks for the comment.
        let mid = || Doc::concat(vec![Doc::gap(), Doc::comment("/* cccc */"), Doc::space()]);
        let opening = || {
            Doc::concat(vec![
                Doc::newlines(1),
                Doc::comment("/* cccc */"),
                Doc::space(),
            ])
        };
        let chain = |left: &'static str, right: &'static str, comments: Doc| {
            Doc::lead(vec![
                Doc::text(left),
                Doc::nest(
                    4,
                    vec![
                        Doc::space(),
                        Doc::lead(vec![
                            Doc::line(),
                            comments,
                            Doc::text("||"),
                            Doc::lead(vec![Doc::line(), Doc::text(right)]),
                        ]),
                    ],
                ),
            ])
        };
        // `aaaa  /* cccc */ || bbbb` is twenty-five columns
        assert_eq!(
            at(&chain("aaaa", "bbbb", mid()), 25),
            "aaaa  /* cccc */ || bbbb"
        );
        // the operand does not fit after the operator: the line of the operator stands
        // `aaaa  /* cccc */ || bbbbbbbbbb` is thirty columns: one less, and it breaks
        assert_eq!(
            at(&chain("aaaa", "bbbbbbbbbb", mid()), 30),
            "aaaa  /* cccc */ || bbbbbbbbbb"
        );
        assert_eq!(
            at(&chain("aaaa", "bbbbbbbbbb", mid()), 29),
            "aaaa  /* cccc */ ||\n    bbbbbbbbbb"
        );
        // the comment does not fit on the line of the left operand: it goes to the line
        // below with the operator, and the operand stays after the operator there
        assert_eq!(
            at(&chain("aaaaaaaaaaaaaaaaaaaa", "bbbb", mid()), 26),
            "aaaaaaaaaaaaaaaaaaaa\n    /* cccc */ || bbbb"
        );
        assert_eq!(
            at(&chain("aaaaaaaaaaaaaaaaaaaa", "bbbb", opening()), 26),
            "aaaaaaaaaaaaaaaaaaaa\n    /* cccc */ || bbbb"
        );
        // where the three do not fit, the operand goes to the line below, from either form
        for comments in [mid(), opening()] {
            assert_eq!(
                at(
                    &chain("aaaaaaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbb", comments),
                    26
                ),
                "aaaaaaaaaaaaaaaaaaaa\n    /* cccc */ ||\n    bbbbbbbbbbbbbbbb"
            );
        }
    }

    #[test]
    fn a_comment_moved_below_a_value_keeps_the_value_after_it() {
        // The value after `=`, with a comment before it which does not end its line: the
        // comment and the value stand on the line when they fit, and on the line below
        // when they do not, the value after the comment when the two fit there. Found on
        // that line again, with the value after it, the comment is written the same way.
        let mid = || Doc::concat(vec![Doc::gap(), Doc::comment("/* cccc */"), Doc::line()]);
        let opening = || {
            Doc::concat(vec![
                Doc::newlines(1),
                Doc::comment("/* cccc */"),
                Doc::line(),
            ])
        };
        let binding = |comments: Doc| {
            Doc::concat(vec![
                Doc::text("xxxxxxxxxxxx ="),
                Doc::lead(vec![Doc::nest(
                    4,
                    vec![Doc::line(), Doc::lead(vec![comments, Doc::text("bbbb")])],
                )]),
            ])
        };
        // `xxxxxxxxxxxx =  /* cccc */ bbbb` is thirty-one columns
        assert_eq!(at(&binding(mid()), 31), "xxxxxxxxxxxx =  /* cccc */ bbbb");
        // the value does not fit after the comment: it goes to the line below
        assert_eq!(
            at(&binding(mid()), 30),
            "xxxxxxxxxxxx =  /* cccc */\n    bbbb"
        );
        // `xxxxxxxxxxxx =  /* cccc */` is twenty-six columns. Up to there the comment
        // ends the line and the value goes below; found on a line of its own, it stays
        // there with the value after it. Either is written again as it is
        for width in 26..=30 {
            assert_eq!(
                at(&binding(mid()), width),
                "xxxxxxxxxxxx =  /* cccc */\n    bbbb"
            );
            assert_eq!(
                at(&binding(opening()), width),
                "xxxxxxxxxxxx =\n    /* cccc */ bbbb"
            );
        }
        // the comment does not fit on the line: both go to the line below, the value
        // after the comment; and from a line of its own the comment is written so
        for width in 19..=25 {
            let want = "xxxxxxxxxxxx =\n    /* cccc */ bbbb";
            assert_eq!(at(&binding(mid()), width), want);
            assert_eq!(at(&binding(opening()), width), want);
        }
        // where the two do not fit on a line, the value goes to the line below
        for comments in [mid(), opening()] {
            assert_eq!(
                at(&binding(comments), 18),
                "xxxxxxxxxxxx =\n    /* cccc */\n    bbbb"
            );
        }
    }

    #[test]
    fn the_measurement_writes_the_line_as_the_rendering_does() {
        // a space and then the gap before a comment are two columns, as they are written
        let doc = Doc::lead(vec![
            Doc::text("aaaa"),
            Doc::nest(
                4,
                vec![
                    Doc::space(),
                    Doc::text("||"),
                    Doc::line(),
                    Doc::concat(vec![Doc::gap(), Doc::comment("/* c */"), Doc::space()]),
                    Doc::text("bbbb"),
                ],
            ),
        ]);
        // `aaaa ||  /* c */ bbbb` is twenty-one columns
        assert_eq!(at(&doc, 21), "aaaa ||  /* c */ bbbb");
        assert_eq!(at(&doc, 20), "aaaa ||\n    /* c */ bbbb");
        // at the start of a line a gap is nothing. The line of the group in this lead
        // begins after the break the comment brings: the comment and the gap are written
        // on a line of their own, and the group is measured from the next line
        let doc = Doc::lead(vec![
            Doc::newlines(1),
            Doc::comment("# c"),
            Doc::newlines(1),
            Doc::group(vec![
                Doc::nest(4, vec![Doc::gap(), Doc::comment("/* d */"), Doc::space()]),
                Doc::text("aaaa"),
                Doc::line(),
                Doc::text("bbbb"),
            ]),
        ]);
        // `/* d */ aaaa bbbb` is seventeen columns
        assert_eq!(at(&doc, 18), "# c\n/* d */ aaaa bbbb");
        assert_eq!(at(&doc, 17), "# c\n/* d */ aaaa bbbb");
        assert_eq!(at(&doc, 16), "# c\n/* d */ aaaa\nbbbb");
        // in the middle of a line the gap is two columns
        let doc = Doc::concat(vec![
            Doc::text("xx"),
            Doc::space(),
            Doc::group(vec![
                Doc::nest(4, vec![Doc::gap(), Doc::comment("/* d */"), Doc::space()]),
                Doc::text("aaaa"),
                Doc::line(),
                Doc::text("bbbb"),
            ]),
        ]);
        // `xx  /* d */ aaaa bbbb` is twenty-one columns
        assert_eq!(at(&doc, 21), "xx  /* d */ aaaa bbbb");
        assert_eq!(at(&doc, 20), "xx  /* d */ aaaa\nbbbb");
        // right after an opening bracket the gap is one column
        let doc = Doc::concat(vec![
            Doc::text("("),
            Doc::group(vec![
                Doc::nest(4, vec![Doc::gap(), Doc::comment("/* d */"), Doc::space()]),
                Doc::text("aaaa"),
                Doc::line(),
                Doc::text("bbbb"),
            ]),
            Doc::text(")"),
        ]);
        // `( /* d */ aaaa bbbb)` is twenty columns
        assert_eq!(at(&doc, 20), "( /* d */ aaaa bbbb)");
        assert_eq!(at(&doc, 19), "( /* d */ aaaa\nbbbb)");
    }

    #[test]
    fn a_comment_that_ends_its_line_takes_no_room() {
        // the line is too long only because of the comment that ends it
        let comment = |text: &'static str| {
            Doc::concat(vec![Doc::gap(), Doc::comment(text), Doc::newlines(1)])
        };
        let long = Doc::group(vec![Doc::text("aaaa"), Doc::line(), Doc::text("bbbb")]);
        let doc = Doc::concat(vec![long.clone(), comment("# c"), Doc::text("d")]);
        assert_eq!(at(&doc, 9), "aaaa bbbb  # c\nd");
        // a block comment in the middle of the line is counted
        let doc = Doc::concat(vec![
            long.clone(),
            Doc::gap(),
            Doc::text("/* c */"),
            Doc::space(),
            Doc::text("d"),
        ]);
        assert_eq!(at(&doc, 9), "aaaa\nbbbb  /* c */ d");
        assert_eq!(at(&doc, 20), "aaaa bbbb  /* c */ d");
        // the last comment of a file, and two comments at the end of a line
        let doc = Doc::concat(vec![long.clone(), comment("/* c */")]);
        assert_eq!(at(&doc, 9), "aaaa bbbb  /* c */\n");
        // the same, with no line break after the comment: the end of the document
        let last = |text: &'static str| Doc::concat(vec![Doc::gap(), Doc::comment(text)]);
        let doc = Doc::concat(vec![long.clone(), last("/* c */")]);
        assert_eq!(at(&doc, 9), "aaaa bbbb  /* c */");
        let doc = Doc::concat(vec![
            Doc::group(vec![Doc::text("aaaa"), Doc::line(), Doc::text("bbbb")]),
            last("/* c */"),
        ]);
        assert_eq!(at(&doc, 8), "aaaa\nbbbb  /* c */");
        let doc = Doc::concat(vec![long, comment("/* c */"), comment("# d")]);
        assert_eq!(at(&doc, 9), "aaaa bbbb  /* c */\n# d\n");
        // folded lists on the way are looked through
        let doc = Doc::concat(vec![
            Doc::concat(vec![Doc::group(vec![
                Doc::text("aaaa"),
                Doc::line(),
                Doc::text("bbbb"),
            ])]),
            Doc::concat(vec![comment("# c")]),
        ]);
        assert_eq!(at(&doc, 9), "aaaa bbbb  # c\n");
    }

    #[test]
    fn a_comment_that_opens_the_line_of_a_group_does_not_break_it() {
        // the line break before the comment is written already by the list around it
        let comment = Doc::concat(vec![Doc::newlines(1), Doc::text("/* c */"), Doc::space()]);
        let group = Doc::group(vec![
            comment,
            Doc::fixed("("),
            Doc::nest(4, vec![Doc::soft_line(), Doc::text("2: int")]),
            Doc::soft_line(),
            Doc::fixed(")"),
        ]);
        let doc = Doc::concat(vec![
            Doc::text("f("),
            Doc::newlines(1),
            group,
            Doc::text(","),
        ]);
        assert_eq!(at(&doc, 80), "f(\n/* c */ (2: int),");
        // in the middle of a line the same comment breaks the group
        let comment = Doc::concat(vec![Doc::newlines(1), Doc::text("/* c */"), Doc::space()]);
        let group = Doc::group(vec![
            comment,
            Doc::fixed("("),
            Doc::nest(4, vec![Doc::soft_line(), Doc::text("2")]),
            Doc::soft_line(),
            Doc::fixed(")"),
        ]);
        let doc = Doc::concat(vec![Doc::text("f(a,"), group, Doc::text(")")]);
        assert_eq!(at(&doc, 80), "f(a,\n/* c */ (\n    2\n))");
        // two line breaks asked for at a line that has one: the blank line is a break
        let comment = Doc::concat(vec![Doc::newlines(2), Doc::text("/* c */"), Doc::space()]);
        let group = Doc::group(vec![
            comment,
            Doc::fixed("("),
            Doc::nest(4, vec![Doc::soft_line(), Doc::text("2")]),
            Doc::soft_line(),
            Doc::fixed(")"),
        ]);
        let doc = Doc::concat(vec![
            Doc::text("f("),
            Doc::newlines(1),
            group,
            Doc::text(","),
        ]);
        assert_eq!(at(&doc, 80), "f(\n\n/* c */ (\n    2\n),");
    }

    #[test]
    fn an_indent_only_when_the_group_breaks() {
        let body = || {
            Doc::concat(vec![
                Doc::text("{"),
                Doc::newlines(1),
                Doc::text("a"),
                Doc::newlines(1),
                Doc::text("}"),
            ])
        };
        // flat: the body keeps the indentation it had on the lines it brings
        let doc = Doc::concat(vec![
            Doc::text("=>"),
            Doc::lead(vec![Doc::nest_if_broken(4, vec![Doc::line(), body()])]),
            Doc::text(","),
        ]);
        assert_eq!(at(&doc, 80), "=> {\na\n},");
        // the same with a plain nest: the body's lines are indented, the `=>` line is not
        let doc = Doc::concat(vec![
            Doc::text("=>"),
            Doc::lead(vec![Doc::nest(4, vec![Doc::line(), body()])]),
            Doc::text(","),
        ]);
        assert_eq!(at(&doc, 80), "=> {\n    a\n    },");
        // broken by width: indented as a plain nest is
        let doc = Doc::concat(vec![
            Doc::text("=>"),
            Doc::lead(vec![Doc::nest_if_broken(
                4,
                vec![Doc::line(), Doc::text("bbbbbb")],
            )]),
            Doc::text(","),
        ]);
        assert_eq!(at(&doc, 6), "=>\n    bbbbbb,");
        let doc = Doc::concat(vec![
            Doc::text("=>"),
            Doc::lead(vec![Doc::nest(4, vec![Doc::line(), Doc::text("bbbbbb")])]),
            Doc::text(","),
        ]);
        assert_eq!(at(&doc, 6), "=>\n    bbbbbb,");
    }

    #[test]
    fn a_closer_is_tight_against_what_precedes_it() {
        let doc = Doc::concat(vec![
            Doc::text("a"),
            Doc::space(),
            Doc::text("/* c */"),
            Doc::space(),
            Doc::close(Doc::text(";")),
        ]);
        assert_eq!(at(&doc, 80), "a /* c */;");
        // nothing to take back: nothing changes
        let doc = Doc::concat(vec![Doc::text("("), Doc::close(Doc::text(")"))]);
        assert_eq!(at(&doc, 80), "()");
        // what follows the closer is spaced as usual
        let doc = Doc::concat(vec![
            Doc::text("a"),
            Doc::close(Doc::text(";")),
            Doc::space(),
            Doc::text("b"),
        ]);
        assert_eq!(at(&doc, 80), "a; b");
        // a space that is part of a text is not the renderer's: it stays
        let doc = Doc::concat(vec![Doc::text("a "), Doc::close(Doc::text(";"))]);
        assert_eq!(at(&doc, 80), "a ;");
    }

    #[test]
    fn a_multiline_piece_ends_its_line_and_keeps_its_last_width() {
        let doc = Doc::concat(vec![
            Doc::text("`ab"),
            Doc::newlines(1),
            Doc::text("cd`"),
            Doc::line(),
            Doc::text("e"),
        ]);
        assert_eq!(at(&doc, 80), "`ab\ncd`\ne");
        let piece = Piece::new("`ab\ncd`");
        assert!(piece.multiline);
        assert_eq!(piece.cols, 3);
        // a group around a multiline piece is never flat
        let doc = Doc::concat(vec![
            Doc::group(vec![Doc::text("x"), Doc::soft_line(), Doc::text("ab\ncd")]),
            Doc::line(),
            Doc::text("e"),
        ]);
        assert_eq!(at(&doc, 80), "x\nab\ncd\ne");
    }

    #[test]
    fn width_is_taken_from_the_piece_not_from_its_text() {
        // `gebo` and `fehu` are written, but measured as one rune each
        let doc = Doc::concat(vec![
            Doc::Text(Piece::wide("gebo".to_string(), 1)),
            Doc::group(vec![
                Doc::line(),
                Doc::Text(Piece::wide("fehu".to_string(), 1)),
                Doc::text("xxxx"),
            ]),
            Doc::text("yy"),
        ]);
        // the text has 14 columns; measured in runes it has 9
        assert_eq!(at(&doc, 9), "gebo fehuxxxxyy");
        assert_eq!(at(&doc, 8), "gebo\nfehuxxxxyy");
        assert_eq!(Piece::wide("gebo".to_string(), 1).cols, 1);
        assert_eq!(Piece::fixed("==").cols, 2);
    }

    #[test]
    fn a_piece_is_as_wide_as_its_characters_not_as_its_bytes() {
        // three runes are three columns and nine bytes: a string, a comment or a `0y`
        // literal is written from the source, and measured by what is seen of it
        assert_eq!(Piece::new("\u{16a0}\u{16a2}\u{16a6}").cols, 3);
        assert_eq!(Piece::comment("# \u{16a0}\u{16a2}").cols, 4);
        // of a text over several lines, the last line
        assert_eq!(Piece::new("ab\n\u{16a0}\u{16a2}").cols, 2);
        let doc = Doc::concat(vec![
            Doc::text("x"),
            Doc::group(vec![Doc::line(), Doc::text("\"\u{16a0}\u{16a2}\u{16a6}\"")]),
        ]);
        // `x "…"` with three runes in the string is seven columns
        assert_eq!(at(&doc, 7), "x \"\u{16a0}\u{16a2}\u{16a6}\"");
        assert_eq!(at(&doc, 6), "x\n\"\u{16a0}\u{16a2}\u{16a6}\"");
    }

    /// A chain of three operands with something between its first operator and its
    /// second operand, as the printer builds it: `aaaa + <between> bb + dd`.
    fn chain_with(between: Vec<Doc>) -> Doc {
        let mut rest = vec![Doc::space(), Doc::text("+"), Doc::line()];
        rest.extend(between);
        rest.extend([
            Doc::text("bb"),
            Doc::space(),
            Doc::text("+"),
            Doc::line(),
            Doc::text("dd"),
        ]);
        Doc::lead(vec![Doc::text("aaaa"), Doc::nest(4, rest)])
    }

    #[test]
    fn a_comment_that_ends_a_line_of_a_leading_group_takes_no_room_on_it() {
        // Found by the search of 1,000,000 programs after the measurement of a leading
        // group went on below its first line (seeds 78632, 215618, 284548 and 295082).
        // The comment after the first operator ends its line. It takes no room there,
        // as at the end of any line, and the line below holds the second operator:
        // `    bb + dd` is eleven columns.
        let trailing = || vec![Doc::gap(), Doc::comment("# cccccc"), Doc::newlines(1)];
        assert_eq!(
            at(&chain_with(trailing()), 11),
            "aaaa +  # cccccc\n    bb + dd"
        );
        // one column less, and that line is too long: the chain is broken, and the
        // comment goes below its operator with the operand
        let broken = "aaaa +\n    # cccccc\n    bb +\n    dd";
        assert_eq!(at(&chain_with(trailing()), 10), broken);
        // Formatted again the comment is found on a line of its own. Both texts stay.
        let own_line = || vec![Doc::newlines(1), Doc::comment("# cccccc"), Doc::newlines(1)];
        assert_eq!(at(&chain_with(own_line()), 10), broken);
        assert_eq!(
            at(&chain_with(own_line()), 11),
            "aaaa +\n    # cccccc\n    bb + dd"
        );
    }

    #[test]
    fn a_comment_before_a_token_that_went_below_it_is_measured_the_same_both_times() {
        // `aaaa  /* cccc */ bb + dd`: the comment stands in the middle of the line, and
        // `bb` takes the line below when the three do not fit (the first shape). The
        // next formatting finds the comment ending its line (the second shape). The
        // chain is measured alike on both: the comment takes no room, and `bb + dd`
        // is the line of its operator.
        let parted = Doc::lead(vec![
            Doc::text("aaaa"),
            Doc::lead(vec![
                Doc::gap(),
                Doc::comment("/* cccc */"),
                Doc::line(),
                Doc::text("bb"),
            ]),
            Doc::nest(
                4,
                vec![Doc::space(), Doc::text("+"), Doc::line(), Doc::text("dd")],
            ),
        ]);
        let ends = Doc::lead(vec![
            Doc::text("aaaa"),
            Doc::gap(),
            Doc::comment("/* cccc */"),
            Doc::newlines(1),
            Doc::text("bb"),
            Doc::nest(
                4,
                vec![Doc::space(), Doc::text("+"), Doc::line(), Doc::text("dd")],
            ),
        ]);
        // all of it is 24 columns
        assert_eq!(at(&parted, 24), "aaaa  /* cccc */ bb + dd");
        for width in [7, 12, 15, 16, 23] {
            assert_eq!(
                at(&parted, width),
                "aaaa  /* cccc */\nbb + dd",
                "the first shape at {width}"
            );
        }
        for width in [7, 12, 15, 16, 23, 24] {
            assert_eq!(
                at(&ends, width),
                "aaaa  /* cccc */\nbb + dd",
                "the second shape at {width}"
            );
        }
        // `bb + dd` is seven columns: at six the chain is broken, in both shapes
        assert_eq!(at(&parted, 6), "aaaa  /* cccc */\nbb +\n    dd");
        assert_eq!(at(&ends, 6), "aaaa  /* cccc */\nbb +\n    dd");
    }

    #[test]
    fn the_last_comment_of_a_document_ends_its_line() {
        // `aaaabbbbbb` is ten columns. A comment with nothing at all after it ends its
        // line as one before a line break does, and takes no room: the group fits.
        let list = || {
            Doc::group(vec![
                Doc::text("aaaa"),
                Doc::soft_line(),
                Doc::text("bbbbbb"),
            ])
        };
        let doc = Doc::concat(vec![list(), Doc::comment("# c")]);
        assert_eq!(at(&doc, 10), "aaaabbbbbb# c");
        assert_eq!(at(&doc, 9), "aaaa\nbbbbbb# c");
        // with text after it on the line, the comment is in the middle of the line and
        // takes the room it has
        let doc = Doc::concat(vec![list(), Doc::comment("/* c */"), Doc::text("x")]);
        assert_eq!(at(&doc, 18), "aaaabbbbbb/* c */x");
        assert_eq!(at(&doc, 17), "aaaa\nbbbbbb/* c */x");
    }

    #[test]
    fn the_trailing_comma_comes_and_goes_with_the_break() {
        let doc = list("[", vec![Doc::text("1"), Doc::text("2")], "]");
        assert_eq!(at(&doc, 20), "[1, 2]");
        assert_eq!(at(&doc, 5), "[\n    1,\n    2,\n]");
        let empty = list("(", vec![], ")");
        assert_eq!(at(&empty, 20), "()");
        // once broken, the trailing comma counts for what comes after
        let doc = Doc::concat(vec![
            list("[", vec![Doc::text("aaaa"), Doc::text("bbbb")], "]"),
            Doc::text("cccccc;"),
        ]);
        assert_eq!(at(&doc, 19), "[aaaa, bbbb]cccccc;");
    }

    #[test]
    fn a_nested_group_is_tried_on_its_own() {
        let doc = Doc::concat(vec![
            Doc::text("xx "),
            list(
                "[",
                vec![list("(", vec![Doc::text("1"), Doc::text("2")], ")")],
                "]",
            ),
        ]);
        assert_eq!(at(&doc, 14), "xx [(1, 2)]");
        assert_eq!(
            at(&doc, 9),
            "xx [\n    (\n        1,\n        2,\n    ),\n]"
        );
    }

    #[test]
    fn a_space_the_line_ends_with_is_not_measured_whatever_brings_the_break() {
        // `aaaabbbbbb` is ten columns: the list fits a width of ten exactly
        let list = || {
            Doc::group(vec![
                Doc::text("aaaa"),
                Doc::soft_line(),
                Doc::text("bbbbbb"),
            ])
        };
        // A comment in the middle of the line and the token after it, which takes the line
        // below when the two do not fit. The break is the one of that group: nothing
        // before the group says that the line ends after the comment.
        let parted = Doc::lead(vec![
            Doc::gap(),
            Doc::comment("/* c */"),
            Doc::line(),
            Doc::text("{"),
        ]);
        // What the next formatting finds: the comment ends its line.
        let ends = Doc::concat(vec![
            Doc::gap(),
            Doc::comment("/* c */"),
            Doc::newlines(1),
            Doc::text("{"),
        ]);
        // Either way the line of the list ends after `bbbbbb`, in the tenth column: the
        // space before the comment is taken back by the break, and the comment takes no
        // room. The list is measured the same both times, and written the same.
        for after in [parted, ends] {
            let doc = Doc::concat(vec![list(), Doc::space(), after]);
            assert_eq!(at(&doc, 10), "aaaabbbbbb  /* c */\n{");
            assert_eq!(at(&doc, 9), "aaaa\nbbbbbb  /* c */\n{");
        }
        // a space with text after it on the line is measured as ever
        let doc = Doc::concat(vec![list(), Doc::space(), Doc::text("{")]);
        assert_eq!(at(&doc, 12), "aaaabbbbbb {");
        assert_eq!(at(&doc, 11), "aaaa\nbbbbbb {");
    }

    #[test]
    fn a_leading_group_is_measured_on_every_line_its_own_breaks_stand_on() {
        // A chain whose first operand brings a line break of its own. The operators
        // stand on the line the operand ends on, and that line is measured as the first
        // one is: the chain breaks when it is too long.
        let chain = |first: Doc| {
            Doc::lead(vec![
                first,
                Doc::nest(
                    4,
                    vec![
                        Doc::space(),
                        Doc::text("+"),
                        Doc::line(),
                        Doc::text("bbbb"),
                        Doc::space(),
                        Doc::text("+"),
                        Doc::line(),
                        Doc::text("cccc"),
                    ],
                ),
            ])
        };
        let list = || Doc::concat(vec![Doc::text("["), Doc::newlines(1), Doc::text("]")]);
        // `] + bbbb + cccc` is fifteen columns
        assert_eq!(at(&chain(list()), 15), "[\n] + bbbb + cccc");
        assert_eq!(at(&chain(list()), 14), "[\n] +\n    bbbb +\n    cccc");
        // what follows the group on its last line counts there too
        let doc = Doc::concat(vec![chain(list()), Doc::text(";")]);
        assert_eq!(at(&doc, 16), "[\n] + bbbb + cccc;");
        assert_eq!(at(&doc, 15), "[\n] +\n    bbbb +\n    cccc;");
        // A line that holds none of the breaks of the group does not break it, however
        // long: no break of the group would shorten it.
        let long = || {
            Doc::concat(vec![
                Doc::text("["),
                Doc::newlines(1),
                Doc::text("xxxxxxxxxxxxxxxxxxxx"),
                Doc::newlines(1),
                Doc::text("]"),
            ])
        };
        assert_eq!(
            at(&chain(long()), 15),
            "[\nxxxxxxxxxxxxxxxxxxxx\n] + bbbb + cccc"
        );
        // A line that is too long before the first break of the group on it: the group
        // takes every break it has there all the same.
        let ends_long = || {
            Doc::concat(vec![
                Doc::text("["),
                Doc::newlines(1),
                Doc::text("xxxxxxxxxxxxxxxxxxxx]"),
            ])
        };
        assert_eq!(
            at(&chain(ends_long()), 15),
            "[\nxxxxxxxxxxxxxxxxxxxx] +\n    bbbb +\n    cccc"
        );
        // the value after `=`: its one break stands before all of its lines, and the
        // lines below the first never break it
        let value = Doc::concat(vec![
            Doc::text("x ="),
            Doc::lead(vec![
                Doc::line(),
                Doc::text("{"),
                Doc::newlines(1),
                Doc::text("yyyyyyyyyyyyyyyyyyyy"),
                Doc::newlines(1),
                Doc::text("};"),
            ]),
        ]);
        assert_eq!(at(&value, 15), "x = {\nyyyyyyyyyyyyyyyyyyyy\n};");
    }
}
