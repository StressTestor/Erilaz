//! The walk of the syntax tree, in step with the tokens.
//!
//! Every token is taken from the stream exactly where the tree says it is. What is
//! written for a token comes from the tree where the tree knows it: a keyword as its rune
//! or its alias, a name from its runes. A string, a comment and the digits of a literal
//! are written from the source, byte for byte. If the walk ever meets a token it did not
//! expect, that is an internal error (E6001): the formatter never writes a file it could
//! not follow.
//!
//! The lines are decided by the document. Two things in the source are kept as they were,
//! because the tree does not hold them: where the comments are, each with the line breaks
//! it had around it, and the blank lines between statements (one at most).
//!
//! The parentheses are decided here and not kept from the source. A pair that the tree
//! does not need is dropped; a pair that an expression needs in its place, to parse back
//! to the same tree, is written. Which pairs those are is [`needs_parens`], position by
//! position, and nothing else.

use erilaz_core::Style;
use erilaz_core::diag::Diagnostic;
use erilaz_core::runes::{Keyword, ident_text};
use erilaz_core::span::usize_of;
use erilaz_lexer::{Comment, Token, TokenKind};
use erilaz_syntax::Chunk;
use erilaz_syntax::ast::*;

use crate::doc::{Doc, Piece, render};
use crate::{FMT_INDENT, FMT_MAX_WIDTH};

/// The result of every step of the walk.
type R<T> = Result<T, Diagnostic>;

/// Format from the lexer's tokens and the parser's tree.
pub(crate) fn print(src: &[u8], chunk: &Chunk, tokens: &[Token], style: Style) -> R<String> {
    let mut printer = Printer {
        src,
        chunk,
        tokens,
        closes: matching_closes(tokens, chunk),
        pos: 0,
        style,
        leads_taken: 0,
        opening: Vec::new(),
        skipped: Vec::new(),
        taken: Vec::new(),
    };
    let doc = printer.chunk(chunk)?;
    // the walk followed every token to the end, and left no parenthesis unaccounted for
    let at_end = printer.pos.checked_add(1) == Some(tokens.len()) && printer.at(&TokenKind::Eof);
    if !at_end
        || !printer.skipped.is_empty()
        || !printer.taken.is_empty()
        || !printer.opening.is_empty()
    {
        return Err(Diagnostic::internal(
            "the formatter did not reach the end of the file with the tokens",
        ));
    }
    let mut text = render(&doc, FMT_MAX_WIDTH);
    // the file ends with one line break, also when the last comment was followed by more
    while text.ends_with('\n') {
        text.pop();
    }
    if !text.is_empty() {
        text.push('\n');
    }
    Ok(text)
}

/// For each token that is a `(` which made no node: the index of the token of its `)`.
fn matching_closes(tokens: &[Token], chunk: &Chunk) -> Vec<Option<usize>> {
    let mut closes = vec![None; tokens.len()];
    let mut open: Vec<usize> = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        match token.kind {
            TokenKind::LParen => open.push(i),
            TokenKind::RParen => {
                if let Some(start) = open.pop()
                    && tokens
                        .get(start)
                        .is_some_and(|t| chunk.is_redundant_paren(t.span.start))
                    && let Some(slot) = closes.get_mut(start)
                {
                    *slot = Some(i);
                }
            }
            _ => {}
        }
    }
    closes
}

/// Where an expression stands. It decides the parentheses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pos {
    /// After `=`, `:`, `,`, `(`, `[`, `gebo`, or on the right of an operator: anything
    /// stands here as it is written.
    Value,
    /// Where a statement could stand, and the last expression of a block. A `{` here
    /// would not start an expression, so a map literal and a block need parentheses.
    Statement,
    /// Right before a `{` that belongs to what follows: the condition of an `isaz` or of
    /// a `raido`, what a `raido` iterates, the key of a map, the value matched by a
    /// `mannaz`, and the body of a closure that is no block. Anything that could take that
    /// `{` for its own needs parentheses.
    Tail,
    /// After the `=>` of an arm. A block there is the arm's own, and anything else stands
    /// as it is, except a map literal: a `{` after `=>` opens a block, never a map.
    ArmBody,
    /// An operand, on the left of an operator with this binding power.
    Left(u8),
    /// An operand, on the right of an operator with this binding power.
    Right(u8),
    /// Under a unary operator.
    Unary,
    /// What a call, an index or a field is applied to.
    Receiver,
}

/// An expression that needs no parentheses to be an operand: a name, a literal, a list,
/// a map, a call, an index, a field, or an ascription, which brings its own.
fn is_atom(expr: &Expr) -> bool {
    matches!(
        expr.kind,
        ExprKind::Ident(_)
            | ExprKind::Unit
            | ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Str(_)
            | ExprKind::List(_)
            | ExprKind::Map(_)
            | ExprKind::Call { .. }
            | ExprKind::Index { .. }
            | ExprKind::Field { .. }
            | ExprKind::Ascribe { .. }
    )
}

/// An atom that starts with no `{`: the expressions that stand as an operand bare.
fn is_simple(expr: &Expr) -> bool {
    is_atom(expr) && !matches!(expr.kind, ExprKind::Map(_))
}

/// An expression whose parentheses are written tight around it, with the line breaks it
/// brings itself: `(\isaz … { … })`, `({ … })`, `(|\x| … )`.
fn is_tight(expr: &Expr) -> bool {
    matches!(
        expr.kind,
        ExprKind::Map(_) | ExprKind::Block(_) | ExprKind::Closure(_)
    ) || expr.is_block_form()
}

/// Does `expr` need parentheses to stand in `pos` and to parse back as the tree has it?
fn needs_parens(expr: &Expr, pos: Pos) -> bool {
    match pos {
        Pos::Value => false,
        Pos::ArmBody => matches!(expr.kind, ExprKind::Map(_)),
        Pos::Statement => matches!(expr.kind, ExprKind::Map(_) | ExprKind::Block(_)),
        // a closure's body that is a block in parentheses is not the closure's block
        Pos::Tail => is_tight(expr),
        Pos::Left(bp) => match &expr.kind {
            // a looser operator on the left, or a comparison on the left of one: `(a + b) * c`
            ExprKind::Binary { op, .. } => {
                op.binding_power() < bp || (op.binding_power() == bp && !op.chains())
            }
            _ => bare_operand(expr),
        },
        // an operator that binds no tighter on the right: `a - (b - c)`; `a + (b * c)` is free
        Pos::Right(bp) => match &expr.kind {
            ExprKind::Binary { op, .. } => op.binding_power() <= bp,
            _ => bare_operand(expr),
        },
        Pos::Unary => bare_operand(expr),
        Pos::Receiver => !is_simple(expr),
    }
}

/// Does the expression need parentheses to be the operand of an operator? A unary
/// expression binds tighter than any operator and needs none: `-\a * \b`, `\a - -\b`.
fn bare_operand(expr: &Expr) -> bool {
    !is_simple(expr) && !matches!(expr.kind, ExprKind::Unary { .. })
}

/// `(`, the expression, `)`: on one line when it fits, indented inside when it does not.
fn paren(inner: Doc) -> Doc {
    Doc::group(vec![
        Doc::fixed("("),
        Doc::nest(FMT_INDENT, vec![Doc::soft_line(), inner]),
        Doc::soft_line(),
        Doc::close(Doc::fixed(")")),
    ])
}

/// `(`, the expression, `)`, with nothing added inside: for what brings its own lines.
fn paren_tight(inner: Doc) -> Doc {
    Doc::concat(vec![Doc::fixed("("), inner, Doc::close(Doc::fixed(")"))])
}

/// The value of a binding, of an assignment or of an arm, after its `=` or `=>`: on the
/// line when the line fits, below it indented when it does not. What must break inside it
/// does not break it.
fn value_line(value: Doc) -> Doc {
    Doc::lead(vec![Doc::nest_if_broken(
        FMT_INDENT,
        vec![Doc::line(), value],
    )])
}

/// A value that takes a line of its own below `=` or `=>`, indented, after the comments
/// that brought its line break. A comment brings the line break: one that opens the line
/// of the value, or one that trails the line of `=` and ends it. Whatever the width the
/// break stays, and so does the line of the value: kept on the line of `=` when that
/// line fits, the value would not be indented. The line break is written in the
/// indentation even when the comment has written it already, so that the value begins
/// there, and not in the first column. A comment that opens a line of its own begins
/// it at the indentation of the value too.
fn own_line(comments: Doc, value: Doc) -> Doc {
    Doc::nest(FMT_INDENT, vec![comments, Doc::newlines(1), value])
}

/// A `(` which made no node and was skipped. The expression it wraps is known, but not
/// where it ends: an expression and its first operand begin at the same token, and the
/// pair is the one of either. Its `)` is met later, and the pair is kept until the
/// expression it wraps is printed: that is where its comments belong.
struct SkippedParen {
    /// The comments before the `(`, when the pair is written again.
    lead: Doc,
    /// The index of the token of its `)`.
    close_at: usize,
    /// The expression between its parentheses.
    wraps: NodeId,
}

/// A skipped pair whose `)` was met. It waits for the expression it wraps to end.
struct TakenParen {
    /// The comments before the `(`.
    lead: Doc,
    /// The comments before the `)`.
    close_lead: Doc,
    /// The expression between its parentheses.
    wraps: NodeId,
}

/// The comments before a token, and how the last of them ends.
enum Lead {
    /// There are none.
    None,
    /// The last of them ends its line: what comes is on the line below, whatever the
    /// width, and the break is written already.
    Ends(Doc),
    /// The last of them does not end its line: what comes is parted from it by a line
    /// break in place of a space, taken when the two do not fit on one line.
    Parted(Doc),
}

struct Printer<'a> {
    src: &'a [u8],
    chunk: &'a Chunk,
    tokens: &'a [Token],
    /// For each token, from [`matching_closes`].
    closes: Vec<Option<usize>>,
    /// The next token.
    pos: usize,
    style: Style,
    /// How many of the comments before the next token were written already.
    leads_taken: usize,
    /// The comments before the `(` of a skipped pair that is not written again. They
    /// wait for the first token of the expression the pair introduced and are written
    /// before it: that is where the next formatting finds them, with no parenthesis
    /// left before them. Written before the expression instead, they would stand outside
    /// the group of its first operand then, and inside it the next time.
    opening: Vec<Comment>,
    /// The skipped parentheses whose `)` was not met yet, the innermost last.
    skipped: Vec<SkippedParen>,
    /// The skipped parentheses whose `)` was met, in the order they were met. Each waits
    /// for the expression it wraps to end.
    taken: Vec<TakenParen>,
}

impl<'a> Printer<'a> {
    // ---- tokens and comments --------------------------------------------------------

    fn internal(what: &str) -> Diagnostic {
        Diagnostic::internal(what)
    }

    fn cur(&self) -> R<&Token> {
        self.tokens
            .get(self.pos)
            .ok_or_else(|| Self::internal("the formatter ran past the last token"))
    }

    fn lost_step(&self, token: &Token) -> Diagnostic {
        Self::internal(&format!(
            "the formatter lost step with the tokens: met {} at byte {}",
            token.kind.describe(),
            token.span.start
        ))
    }

    fn peek(&self) -> R<&TokenKind> {
        Ok(&self.cur()?.kind)
    }

    fn at(&self, kind: &TokenKind) -> bool {
        self.tokens.get(self.pos).is_some_and(|t| t.kind == *kind)
    }

    /// The expression the next token's pair of parentheses wraps, when it is a `(` that
    /// made no node.
    fn at_redundant_paren(&self) -> Option<NodeId> {
        let token = self.tokens.get(self.pos)?;
        if token.kind == TokenKind::LParen {
            self.chunk.redundant_paren(token.span.start)
        } else {
            None
        }
    }

    /// Does a comment that ends its line come before the next token? Then nothing more
    /// is written on this line.
    fn lead_ends_line(&self) -> bool {
        self.cur()
            .is_ok_and(|token| token.lead.last().is_some_and(|c| c.nl_after > 0))
    }

    /// A run of the source, byte for byte: it is valid UTF-8, or the lexer said so.
    fn verbatim(&self, token: &Token) -> R<String> {
        let bytes = self
            .src
            .get(usize_of(token.span.start)..usize_of(token.span.end))
            .ok_or_else(|| Self::internal("a token lies outside its source"))?;
        let text = std::str::from_utf8(bytes)
            .map_err(|_| Self::internal("a token is not UTF-8 in a source the lexer accepted"))?;
        Ok(text.to_string())
    }

    /// What is written for a token.
    fn piece(&self, token: &Token) -> R<Piece> {
        match &token.kind {
            TokenKind::Keyword(kw) => Ok(Piece::wide(kw.text(self.style), 1)),
            TokenKind::Ident(name) => Ok(Piece::wide(
                ident_text(name, self.style),
                name.chars().count(),
            )),
            TokenKind::Int(_) | TokenKind::Float(_) | TokenKind::Str(_) => {
                Ok(Piece::new(self.verbatim(token)?))
            }
            other => Ok(Piece::fixed(other.text())),
        }
    }

    /// A comment where it was: on its own line or at the end of one, with the line breaks
    /// it had around it. `cap` limits the line breaks kept before it: no blank line right
    /// after `{`, or at the start of a file. `last_at_eof` is the last comment of the
    /// file: nothing is written after it. `part` is what comes after a comment that does
    /// not end its line: a space, or a line break that is taken only when the line needs
    /// it.
    fn comment(comment: &Comment, cap: u8, last_at_eof: bool, part: Doc) -> Doc {
        let before = if comment.nl_before == 0 {
            Doc::gap()
        } else {
            Doc::newlines(comment.nl_before.min(cap))
        };
        let after = if comment.nl_after == 0 {
            if last_at_eof { Doc::nothing() } else { part }
        } else {
            Doc::newlines(comment.nl_after)
        };
        Doc::concat(vec![before, Doc::comment(comment.text.to_string()), after])
    }

    /// The comments before the next token, and those a skipped `(` had before it. Written
    /// once, by whoever comes first. Each is followed by a space when it does not end
    /// its line.
    fn leads(&mut self, cap: u8) -> R<Doc> {
        let parts: Vec<Doc> = self
            .lead_comments()?
            .iter()
            .map(|comment| Self::comment(comment, cap, false, Doc::space()))
            .collect();
        Ok(Doc::concat(parts))
    }

    /// Like [`Printer::leads`], for a token ([`Printer::tok`]) or a statement, an item
    /// or the like ([`Printer::led`]) that may take the line below its comments. A
    /// comment that does not end its line is followed by a line break in place of the
    /// space, and what comes decides whether it is taken.
    fn soft_leads(&mut self, cap: u8) -> R<Lead> {
        Ok(Self::parting(&self.lead_comments()?, cap))
    }

    /// These comments as [`Printer::soft_leads`] writes them.
    fn parting(comments: &[Comment], cap: u8) -> Lead {
        let count = comments.len();
        if count == 0 {
            return Lead::None;
        }
        // the last comment is followed by a line break, the others by a space
        let last = count.saturating_sub(1);
        let parts: Vec<Doc> = comments
            .iter()
            .enumerate()
            .map(|(i, comment)| {
                let part = if i == last { Doc::line() } else { Doc::space() };
                Self::comment(comment, cap, false, part)
            })
            .collect();
        let ends_line = comments
            .get(count.saturating_sub(1))
            .is_some_and(|comment| comment.nl_after > 0);
        if ends_line {
            Lead::Ends(Doc::concat(parts))
        } else {
            Lead::Parted(Doc::concat(parts))
        }
    }

    /// The comments before code that is printed at once, as [`Printer::tok`] writes
    /// them: the code takes the line below when it does not fit after them.
    fn parting_doc(comments: &[Comment], cap: u8) -> Doc {
        match Self::parting(comments, cap) {
            Lead::None => Doc::nothing(),
            Lead::Ends(comments) => comments,
            Lead::Parted(comments) => Doc::lead(vec![comments, Doc::line()]),
        }
    }

    /// The comments before the next token that were not written yet, and first those a
    /// skipped `(` had before it. They are written once: all are marked as written.
    fn lead_comments(&mut self) -> R<Vec<Comment>> {
        let comments: Vec<Comment> = self.cur()?.lead.clone();
        // what a skipped `(` had before it comes first
        let mut all: Vec<Comment> = std::mem::take(&mut self.opening);
        all.extend(comments.iter().skip(self.leads_taken).cloned());
        self.leads_taken = comments.len();
        Ok(all)
    }

    /// The comments before what comes, and then what comes. What comes stands on the
    /// line of the last comment when the two fit on it, and on the line below, at the
    /// same indentation, when they do not. A comment that ends its line takes the break
    /// with it, whatever the width.
    fn led(&mut self, cap: u8, print: impl FnOnce(&mut Self) -> R<Doc>) -> R<Doc> {
        let comments = self.soft_leads(cap)?;
        if matches!(comments, Lead::None) {
            return print(self);
        }
        let doc = print(self)?;
        Ok(match comments {
            // a break was written already
            Lead::Ends(comments) => Doc::concat(vec![comments, doc]),
            // the line below only when the two do not fit on one line
            Lead::Parted(comments) => Doc::lead(vec![comments, Doc::line(), doc]),
            Lead::None => doc,
        })
    }

    /// Like [`Printer::led`], for a statement or an item that follows another. No two of
    /// them share a line: a comment that trails the line of the one before and does not
    /// end it is followed by a line break, whatever the width.
    fn led_next(&mut self, cap: u8, print: impl FnOnce(&mut Self) -> R<Doc>) -> R<Doc> {
        let trails = self
            .cur()
            .is_ok_and(|token| token.lead.last().is_some_and(|c| c.nl_before == 0));
        match self.soft_leads(cap)? {
            Lead::None => print(self),
            Lead::Ends(comments) => {
                let doc = print(self)?;
                Ok(Doc::concat(vec![comments, doc]))
            }
            Lead::Parted(comments) => {
                let doc = print(self)?;
                if trails {
                    Ok(Doc::concat(vec![comments, Doc::newlines(1), doc]))
                } else {
                    Ok(Doc::lead(vec![comments, Doc::line(), doc]))
                }
            }
        }
    }

    /// The comments before the end of the file.
    fn eof_leads(&mut self) -> R<Doc> {
        let comments: Vec<Comment> = self.cur()?.lead.clone();
        let count = comments.len();
        let mut parts = Vec::new();
        let last = count.saturating_sub(1);
        for (i, comment) in comments.iter().enumerate().skip(self.leads_taken) {
            parts.push(Self::comment(comment, 2, i == last, Doc::space()));
        }
        self.leads_taken = count;
        Ok(Doc::concat(parts))
    }

    /// How many of the comments before the next token trail the line of the token before
    /// it and end that line: they were written after that token, on its line.
    fn trailing_comments(&self) -> usize {
        let Some(token) = self.tokens.get(self.pos) else {
            return 0;
        };
        let mut count = 0usize;
        for comment in &token.lead {
            if comment.nl_before != 0 {
                break;
            }
            count = count.saturating_add(1);
        }
        match token.lead.get(count.saturating_sub(1)) {
            // the last of them ends the line: a `#` comment, or one followed by a break
            Some(comment) if count > 0 && comment.nl_after > 0 => count,
            _ => 0,
        }
    }

    /// The comments before the next token that trail the line of the token before it and
    /// end that line. They are written after that token, on its own line, so that neither
    /// the token stands alone below the comment nor the comment on a line of its own.
    fn take_trailing_comments(&mut self) -> R<Doc> {
        let count = self.trailing_comments();
        let comments: Vec<Comment> = self.cur()?.lead.clone();
        let mut parts = Vec::new();
        for comment in comments.iter().take(count) {
            parts.push(Self::comment(comment, 2, false, Doc::space()));
        }
        self.leads_taken = self.leads_taken.max(count);
        Ok(Doc::concat(parts))
    }

    /// Is a token of this kind written right against what precedes it?
    fn closes(kind: &TokenKind) -> bool {
        matches!(
            kind,
            TokenKind::RParen
                | TokenKind::RBracket
                | TokenKind::RBrace
                | TokenKind::Comma
                | TokenKind::Semi
        )
    }

    /// Consume the next token, which must be of this kind: its comments and its text.
    ///
    /// After a comment that does not end its line, the token goes to the line below,
    /// where the line began, when the comment and what follows it on the line do not
    /// fit on it: a comment can be neither moved nor broken, and this is the one break
    /// it allows. The indentation is the same after a comment that ends its line, so
    /// that the two format alike.
    ///
    /// A closing bracket, a comma or a `;` never moves for a comment, and never stands
    /// alone below one: it is written tight against the comment before it, on its line,
    /// whatever the width. A comment is neither moved nor broken, and a line may be long
    /// for one.
    fn tok(&mut self, kind: &TokenKind) -> R<Doc> {
        if Self::closes(kind) {
            let comments = self.leads(2)?;
            let (_, text) = self.take(kind.clone())?;
            return Ok(Doc::concat(vec![comments, Doc::close(text)]));
        }
        let comments = self.soft_leads(2)?;
        let (_, text) = self.take(kind.clone())?;
        Ok(match comments {
            Lead::None => text,
            Lead::Ends(comments) => Doc::concat(vec![comments, text]),
            Lead::Parted(comments) => Doc::lead(vec![comments, Doc::line(), text]),
        })
    }

    fn kw(&mut self, kw: Keyword) -> R<Doc> {
        self.tok(&TokenKind::Keyword(kw))
    }

    fn ident(&mut self, ident: &Ident) -> R<Doc> {
        self.tok(&TokenKind::Ident(ident.name.clone()))
    }

    /// A number or a string literal, as it was written.
    fn literal(&mut self) -> R<Doc> {
        let kind = self.peek()?.clone();
        match kind {
            TokenKind::Int(_) | TokenKind::Float(_) | TokenKind::Str(_) => self.tok(&kind),
            _ => Err(self.lost_step(self.cur()?)),
        }
    }

    /// The optional comma after the last item of a list. The comma itself is written only
    /// when the list is broken, so only its comments are returned.
    fn trailing(&mut self) -> R<Doc> {
        if self.at(&TokenKind::Comma) {
            let (lead, _) = self.take(TokenKind::Comma)?;
            Ok(lead)
        } else {
            Ok(Doc::nothing())
        }
    }

    /// A comma that is in the source. When a comment that ends its line comes after it,
    /// the comma is written first, so that it stays at the end of the line of its item
    /// and does not stand alone below the comment.
    fn comma_token(&mut self) -> R<Doc> {
        if self.lead_ends_line() {
            let (lead, text) = self.take(TokenKind::Comma)?;
            Ok(Doc::concat(vec![text, lead]))
        } else {
            self.tok(&TokenKind::Comma)
        }
    }

    /// A comma that is written in any case: the one in the source, with its comments, or
    /// one that is added.
    fn comma_kept(&mut self) -> R<Doc> {
        if self.at(&TokenKind::Comma) {
            self.comma_token()
        } else {
            Ok(Doc::fixed(","))
        }
    }

    /// A comma that is written only when the source has one: after the last arm.
    fn comma_if_present(&mut self) -> R<Doc> {
        if self.at(&TokenKind::Comma) {
            self.comma_token()
        } else {
            Ok(Doc::nothing())
        }
    }

    /// The lines before the next statement. None when a comment that trails the line
    /// above brings its own line breaks; one line otherwise; two when the source kept a
    /// blank line there.
    fn boundary(&self) -> Doc {
        match self.cur() {
            Ok(token) if token.lead.first().is_some_and(|c| c.nl_before == 0) => Doc::nothing(),
            Ok(token) => Doc::newlines(
                token
                    .lead
                    .first()
                    .map_or(token.nl_before, |c| c.nl_before)
                    .max(1),
            ),
            Err(_) => Doc::newlines(1),
        }
    }

    /// Skip the parentheses that open right where an expression begins. Each wraps the
    /// expression it encloses, which may be this one or the operand it begins with: an
    /// expression and its first operand begin at the same token. The `)` of each is met
    /// where that expression ends, and the pair is kept until then.
    ///
    /// `again`: the expression is written in parentheses again. The comments before a
    /// skipped `(` go before them, as they were before the ones of the source. Otherwise
    /// no parenthesis is left before them, and they go to [`Printer::opening`].
    fn skip_parentheses(&mut self, again: bool) -> R<()> {
        while let Some(wraps) = self.at_redundant_paren() {
            let close_at = self.closes.get(self.pos).copied().flatten();
            // the comments before this `(` that were not written yet, and those queued
            // before them
            let own: Vec<Comment> = self
                .cur()?
                .lead
                .iter()
                .skip(self.leads_taken)
                .cloned()
                .collect();
            let mut queued = std::mem::take(&mut self.opening);
            let _ = self.take(TokenKind::LParen)?;
            let lead = if again {
                // written before the parentheses, in the order they had
                queued.extend(own);
                Self::parting_doc(&queued, 2)
            } else {
                // dropped: they wait for the first token of the expression
                queued.extend(own);
                self.opening = queued;
                Doc::nothing()
            };
            match close_at {
                Some(close_at) => self.skipped.push(SkippedParen {
                    lead,
                    close_at,
                    wraps,
                }),
                None => return Err(Self::internal("a `(` whose `)` is not there")),
            }
        }
        Ok(())
    }

    /// Meet the `)` of the skipped parentheses that stands where the printing has come:
    /// the expression they wrap has just ended, or is about to. They are kept in
    /// [`Printer::taken`] until the expression each of them wraps ends.
    fn take_closers(&mut self) -> R<()> {
        while self.skipped.last().is_some_and(|p| p.close_at == self.pos) {
            let (close_lead, _) = self.take(TokenKind::RParen)?;
            if let Some(skipped) = self.skipped.pop() {
                self.taken.push(TakenParen {
                    lead: skipped.lead,
                    close_lead,
                    wraps: skipped.wraps,
                });
            }
        }
        Ok(())
    }

    /// The pairs that wrap `wraps` and are closed by now: the comments before their `(`
    /// go to `before`, those before their `)` to `after`, at the end of the expression.
    /// The pairs of the expressions still open around this one are kept for them.
    fn collect_pairs(&mut self, wraps: NodeId) -> (Vec<Doc>, Vec<Doc>) {
        let taken = std::mem::take(&mut self.taken);
        let mut before = Vec::new();
        let mut after = Vec::new();
        for pair in taken {
            if pair.wraps == wraps {
                // the innermost pair was met first: it goes nearest to the expression
                before.insert(0, pair.lead);
                after.push(pair.close_lead);
            } else {
                self.taken.push(pair);
            }
        }
        (before, after)
    }

    /// What is inside the brackets of a list: the items with the comma tokens between
    /// them, and a trailing comma when the list is broken, or the one of the source with
    /// its comments. `None` for an empty list.
    fn items<T>(
        &mut self,
        items: &[T],
        one: &mut dyn FnMut(&mut Self, &T) -> R<Doc>,
    ) -> R<Option<Vec<Doc>>> {
        if items.is_empty() {
            return Ok(None);
        }
        let mut parts = vec![Doc::soft_line()];
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                let comma = self.comma_token()?;
                // a comment that trails the line of the comma and ends it stays on that
                // line: written before the item instead, it would open the line of the
                // item, and be found there the next time
                let trailing = self.take_trailing_comments()?;
                parts.push(Doc::concat(vec![comma, trailing, Doc::line()]));
            }
            parts.push(self.led(2, |p| one(p, item))?);
        }
        if self.at(&TokenKind::Comma) && self.lead_ends_line() {
            // the comma is written before the comment that ends the line, and no other
            // is added after it
            parts.push(self.comma_token()?);
        } else {
            let trailing = self.trailing()?;
            parts.push(trailing);
            parts.push(Doc::trailing_comma());
        }
        // a comment that trails the line of the last item stays on that line, inside
        parts.push(self.take_trailing_comments()?);
        Ok(Some(parts))
    }

    /// `open`, the items of a list, `close`: on one line when they fit, one to a line
    /// otherwise, with the closing bracket back in the column where the list began. An
    /// empty list is `open` `close`.
    fn brackets(open: Doc, inner: Option<Vec<Doc>>, close: Doc) -> Doc {
        let inner = inner.map_or(Doc::nothing(), |parts| {
            Doc::concat(vec![Doc::nest(FMT_INDENT, parts), Doc::soft_line()])
        });
        Doc::group(vec![open, inner, close])
    }

    /// A list in brackets. The comments before the opening bracket are written before the
    /// list, outside its group: a line comment there ends its line, and the list begins
    /// on the next line, whole. Were the comment inside the group, it would break the
    /// list, and formatting once more would find the comment elsewhere and not break it.
    fn listed(
        &mut self,
        open: TokenKind,
        fill: impl FnOnce(&mut Self) -> R<Option<Vec<Doc>>>,
        close: TokenKind,
    ) -> R<Doc> {
        let (open_lead, open) = self.take(open)?;
        let inner = fill(self)?;
        let (close_lead, close) = self.take(close)?;
        let list = match inner {
            None => Doc::concat(vec![open, close_lead, close]),
            Some(parts) => Self::brackets(
                open,
                Some(parts),
                Doc::concat(vec![close_lead, Doc::close(close)]),
            ),
        };
        if matches!(open_lead, Doc::Nothing) {
            Ok(list)
        } else {
            Ok(Doc::concat(vec![open_lead, list]))
        }
    }

    /// `{`, what `fill` puts inside, `}`. The body is always broken: `fill` starts its
    /// parts with a line break and puts one between its items. A body with nothing in it
    /// and no comment is `{ }`; one with comments that trail the `{` keeps them there.
    fn braced(&mut self, fill: impl FnOnce(&mut Self) -> R<Vec<Doc>>) -> R<Doc> {
        let open = self.tok(&TokenKind::LBrace)?;
        let inner = fill(self)?;
        if inner.is_empty() {
            let token = self.cur()?;
            let all_trailing = token
                .lead
                .iter()
                .all(|c| c.nl_before == 0 && c.nl_after == 0);
            let texts: Vec<String> = token.lead.iter().map(|c| c.text.to_string()).collect();
            if all_trailing {
                let (_, close) = self.take(TokenKind::RBrace)?;
                let mut parts = vec![open];
                for text in texts {
                    parts.push(Doc::space());
                    parts.push(Doc::text(text));
                }
                parts.push(Doc::space());
                parts.push(close);
                return Ok(Doc::concat(parts));
            }
        }
        let (lead, close) = self.take_closing_brace()?;
        if inner.is_empty() && matches!(lead, Doc::Nothing) {
            return Ok(Doc::concat(vec![open, Doc::space(), close]));
        }
        Ok(Doc::concat(vec![
            open,
            Doc::nest(FMT_INDENT, inner),
            Doc::nest(FMT_INDENT, vec![lead]),
            Doc::newlines(1),
            close,
        ]))
    }

    /// The comments before the `}` of a body, and the `}`.
    fn take_closing_brace(&mut self) -> R<(Doc, Doc)> {
        let (lead, close) = self.take(TokenKind::RBrace)?;
        Ok((lead, close))
    }

    /// Consume the next token, which must be of this kind: its comments, and its text.
    fn take(&mut self, kind: TokenKind) -> R<(Doc, Doc)> {
        let lead = self.leads(2)?;
        let token = self.cur()?;
        if token.kind != kind {
            return Err(self.lost_step(token));
        }
        let text = Doc::Text(self.piece(token)?);
        if token.kind != TokenKind::Eof {
            self.pos = self.pos.saturating_add(1);
        }
        self.leads_taken = 0;
        Ok((lead, text))
    }

    // ---- the file ---------------------------------------------------------------------

    fn chunk(&mut self, chunk: &Chunk) -> R<Doc> {
        let mut parts = Vec::new();
        if self.at(&TokenKind::Eof) {
            // a file with nothing but comments, or nothing at all
            parts.push(self.eof_leads()?);
            return Ok(Doc::concat(parts));
        }
        let lead = self.leads(1)?;
        let commented = !matches!(lead, Doc::Nothing);
        parts.push(lead);
        if (!chunk.tops.is_empty() || chunk.tail.is_some()) && !commented {
            // a comment brings the line break after it itself
            parts.push(Doc::newlines(1));
        }
        for (i, top) in chunk.tops.iter().enumerate() {
            if i > 0 {
                parts.push(self.boundary());
                parts.push(self.led_next(2, |p| p.top(top))?);
            } else {
                parts.push(self.led(2, |p| p.top(top))?);
            }
        }
        if let Some(tail) = &chunk.tail {
            if !chunk.tops.is_empty() {
                parts.push(self.boundary());
                parts.push(self.led_next(2, |p| p.expr(tail, Pos::Statement))?);
            } else {
                parts.push(self.led(2, |p| p.expr(tail, Pos::Statement))?);
            }
        }
        // the comments after the last token
        parts.push(self.eof_leads()?);
        Ok(Doc::concat(parts))
    }

    fn top(&mut self, top: &Top) -> R<Doc> {
        match top {
            Top::Item(item) => self.item(item),
            Top::Stmt(stmt) => self.stmt(stmt),
        }
    }

    // ---- declarations ----------------------------------------------------------------

    fn item(&mut self, item: &Item) -> R<Doc> {
        match item {
            Item::Fn(f) => {
                let kw = self.kw(Keyword::Fn)?;
                let name = self.ident(&f.name)?;
                let params = self.params(&f.params)?;
                let arrow = self.tok(&TokenKind::Arrow)?;
                let ret = self.type_expr(&f.ret)?;
                let body = self.block(&f.body)?;
                Ok(Doc::concat(vec![
                    kw,
                    Doc::space(),
                    name,
                    params,
                    Doc::space(),
                    arrow,
                    Doc::space(),
                    ret,
                    Doc::space(),
                    body,
                ]))
            }
            Item::Struct(s) => {
                let kw = self.kw(Keyword::Struct)?;
                let name = self.ident(&s.name)?;
                let body = self.braced(|p| {
                    if s.fields.is_empty() {
                        return Ok(vec![]);
                    }
                    let mut parts = vec![Doc::newlines(1)];
                    for field in &s.fields {
                        let fname = p.ident(&field.name)?;
                        let colon = p.tok(&TokenKind::Colon)?;
                        let ty = p.type_expr(&field.ty)?;
                        // the comma after the field, written or only in the source
                        let comma = p.comma_kept()?;
                        let comments = p.take_trailing_comments()?;
                        parts.push(Doc::concat(vec![
                            fname,
                            colon,
                            Doc::space(),
                            ty,
                            comma,
                            comments,
                        ]));
                        parts.push(Doc::newlines(1));
                    }
                    Ok(parts)
                })?;
                Ok(Doc::concat(vec![
                    kw,
                    Doc::space(),
                    name,
                    Doc::space(),
                    body,
                ]))
            }
            Item::Enum(e) => {
                let kw = self.kw(Keyword::Enum)?;
                let name = self.ident(&e.name)?;
                let body = self.braced(|p| {
                    if e.variants.is_empty() {
                        return Ok(vec![]);
                    }
                    let mut parts = vec![Doc::newlines(1)];
                    for variant in &e.variants {
                        let vname = p.ident(&variant.name)?;
                        let payload = if variant.payload.is_empty() {
                            Doc::nothing()
                        } else {
                            p.listed(
                                TokenKind::LParen,
                                |p: &mut Self| {
                                    p.items(&variant.payload, &mut |p: &mut Self, ty: &TypeExpr| {
                                        p.type_expr(ty)
                                    })
                                },
                                TokenKind::RParen,
                            )?
                        };
                        let comma = p.comma_kept()?;
                        let comments = p.take_trailing_comments()?;
                        parts.push(Doc::concat(vec![vname, payload, comma, comments]));
                        parts.push(Doc::newlines(1));
                    }
                    Ok(parts)
                })?;
                Ok(Doc::concat(vec![
                    kw,
                    Doc::space(),
                    name,
                    Doc::space(),
                    body,
                ]))
            }
        }
    }

    /// `(name: type, …)`: the parameters of a function.
    fn params(&mut self, params: &[Param]) -> R<Doc> {
        self.listed(
            TokenKind::LParen,
            |p| {
                p.items(params, &mut |p: &mut Self, param: &Param| {
                    let name = p.ident(&param.name)?;
                    let colon = p.tok(&TokenKind::Colon)?;
                    let ty = p.type_expr(&param.ty)?;
                    Ok(Doc::concat(vec![name, colon, Doc::space(), ty]))
                })
            },
            TokenKind::RParen,
        )
    }

    fn type_expr(&mut self, t: &TypeExpr) -> R<Doc> {
        match &t.kind {
            TypeExprKind::Unit => {
                let open = self.tok(&TokenKind::LParen)?;
                let close = self.tok(&TokenKind::RParen)?;
                Ok(Doc::concat(vec![open, close]))
            }
            TypeExprKind::Fn { params, ret } => {
                let params = self.listed(
                    TokenKind::LParen,
                    |p| p.items(params, &mut |p: &mut Self, ty: &TypeExpr| p.type_expr(ty)),
                    TokenKind::RParen,
                )?;
                let arrow = self.tok(&TokenKind::Arrow)?;
                let ret = self.type_expr(ret)?;
                Ok(Doc::concat(vec![
                    params,
                    Doc::space(),
                    arrow,
                    Doc::space(),
                    ret,
                ]))
            }
            TypeExprKind::Name { name, args } => {
                let name = self.ident(name)?;
                if args.is_empty() {
                    return Ok(name);
                }
                let args = self.listed(
                    TokenKind::Lt,
                    |p| p.items(args, &mut |p: &mut Self, ty: &TypeExpr| p.type_expr(ty)),
                    TokenKind::Gt,
                )?;
                Ok(Doc::concat(vec![name, args]))
            }
        }
    }

    /// The value after the `=` of a binding or of an assignment, the `=>` of an arm or the
    /// `:` of an entry of a map, with what ends its line: `;` and the comments after it.
    /// `print` writes it from the first token of the value on.
    ///
    /// A comment that ends its line, trailing the line of `=` or on a line of its own,
    /// gives the value a line of its own ([`own_line`]), whatever the width. A comment
    /// that does not end its line keeps the value after it as long as the two fit.
    /// Otherwise the value stands on the line of `=` when that line fits, and below it,
    /// indented, when it does not ([`value_line`]).
    fn value(&mut self, print: impl FnOnce(&mut Self) -> R<Doc>) -> R<Doc> {
        // the comments that trail the line of `=` are written there, where they were
        let trailing = self.take_trailing_comments()?;
        if !matches!(trailing, Doc::Nothing) {
            let value = print(self)?;
            return Ok(own_line(trailing, value));
        }
        // A comment before the value which does not end its line, in the middle of the
        // line of `=` or on a line of its own with the value after it: the value is a
        // lead of its own after the comment. The two stand on the line of `=` when they
        // fit on it, and on the line below, indented, when they do not; there the value
        // stands after the comment when the two fit, and on the line below when they do
        // not. So the comment and the value are written as the next formatting finds
        // them, and writes them again the same way.
        match self.soft_leads(2)? {
            Lead::None => Ok(value_line(print(self)?)),
            Lead::Ends(comments) => {
                let value = print(self)?;
                Ok(own_line(comments, value))
            }
            Lead::Parted(comments) => {
                let value = print(self)?;
                let after = Doc::lead(vec![comments, value]);
                Ok(Doc::lead(vec![Doc::nest(
                    FMT_INDENT,
                    vec![Doc::line(), after],
                )]))
            }
        }
    }

    // ---- statements ------------------------------------------------------------------

    fn stmt(&mut self, stmt: &Stmt) -> R<Doc> {
        match stmt {
            Stmt::Let(l) => {
                let mut head = vec![self.kw(Keyword::Let)?];
                if l.mutable {
                    head.push(Doc::space());
                    head.push(self.kw(Keyword::Mut)?);
                }
                head.push(Doc::space());
                head.push(self.bind_target(&l.target)?);
                if let Some(ty) = &l.ty {
                    head.push(self.tok(&TokenKind::Colon)?);
                    head.push(Doc::space());
                    head.push(self.type_expr(ty)?);
                }
                head.push(Doc::space());
                head.push(self.tok(&TokenKind::Assign)?);
                head.push(self.value(|p| {
                    let value = p.expr(&l.value, Pos::Value)?;
                    let comments = p.take_trailing_comments()?;
                    let semi = p.tok(&TokenKind::Semi)?;
                    Ok(Doc::concat(vec![value, semi, comments]))
                })?);
                Ok(Doc::concat(head))
            }
            Stmt::Assign(a) => {
                let mut head = vec![self.expr(&a.target, Pos::Value)?];
                head.push(Doc::space());
                head.push(self.tok(&TokenKind::Assign)?);
                head.push(self.value(|p| {
                    let value = p.expr(&a.value, Pos::Value)?;
                    let comments = p.take_trailing_comments()?;
                    let semi = p.tok(&TokenKind::Semi)?;
                    Ok(Doc::concat(vec![value, semi, comments]))
                })?);
                Ok(Doc::concat(head))
            }
            Stmt::Expr(e, semi) => {
                let mut doc = self.expr(e, Pos::Statement)?;
                if *semi == Semicolon::Present {
                    let comments = self.take_trailing_comments()?;
                    let semi = self.tok(&TokenKind::Semi)?;
                    doc = Doc::concat(vec![doc, semi, comments]);
                }
                Ok(doc)
            }
        }
    }

    fn bind_target(&mut self, target: &BindTarget) -> R<Doc> {
        match target {
            BindTarget::Name(ident) => self.ident(ident),
            BindTarget::Wild(_) => self.tok(&TokenKind::Underscore),
        }
    }

    /// `{ … }`: the body of a function, a loop, a conditional, a closure, or a block that
    /// is an expression of its own.
    fn block(&mut self, block: &Block) -> R<Doc> {
        self.braced(|p| {
            if block.stmts.is_empty() && block.tail.is_none() {
                return Ok(vec![]);
            }
            // the comments before the first statement come before its line break, so that
            // one which trails the `{` stays there
            let lead = p.leads(1)?;
            let mut parts = Vec::new();
            if matches!(lead, Doc::Nothing) {
                parts.push(Doc::newlines(1));
            }
            parts.push(lead);
            for (i, stmt) in block.stmts.iter().enumerate() {
                if i > 0 {
                    parts.push(p.boundary());
                    parts.push(p.led_next(2, |p| p.stmt(stmt))?);
                } else {
                    parts.push(p.led(2, |p| p.stmt(stmt))?);
                }
            }
            if let Some(tail) = &block.tail {
                if !block.stmts.is_empty() {
                    parts.push(p.boundary());
                    parts.push(p.led_next(2, |p| p.expr(tail, Pos::Statement))?);
                } else {
                    parts.push(p.led(2, |p| p.expr(tail, Pos::Statement))?);
                }
            }
            Ok(parts)
        })
    }

    // ---- expressions ----------------------------------------------------------------

    /// An expression in a position, with the parentheses the position needs and without
    /// the ones the source had and the tree does not. The comments that stood before a
    /// dropped `(` stay before the expression, outside a pair that is written after all:
    /// a comment that trailed the line before still trails it. Those before a dropped `)`
    /// stay at the end of the expression, inside such a pair.
    fn expr(&mut self, e: &Expr, pos: Pos) -> R<Doc> {
        self.expr_at_depth(e, pos)
    }

    fn expr_at_depth(&mut self, e: &Expr, pos: Pos) -> R<Doc> {
        let again = needs_parens(e, pos);
        self.skip_parentheses(again)?;
        // comments queued by a pair skipped around an operand of this expression go
        // before the parentheses written here: none is left before them in the output
        let queued = if again {
            Self::parting_doc(&std::mem::take(&mut self.opening), 2)
        } else {
            Doc::nothing()
        };
        let inner = self.expr_inner(e)?;
        self.take_closers()?;
        let (before, after) = self.collect_pairs(e.id);
        let commented = Doc::concat(vec![inner, Doc::concat(after)]);
        let wrapped = if again {
            if is_tight(e) {
                paren_tight(commented)
            } else {
                paren(commented)
            }
        } else {
            commented
        };
        Ok(Doc::concat(vec![queued, Doc::concat(before), wrapped]))
    }

    fn expr_inner(&mut self, e: &Expr) -> R<Doc> {
        match &e.kind {
            ExprKind::Unit => {
                let open = self.tok(&TokenKind::LParen)?;
                let close = self.tok(&TokenKind::RParen)?;
                Ok(Doc::concat(vec![open, close]))
            }
            ExprKind::Bool(true) => self.kw(Keyword::True),
            ExprKind::Bool(false) => self.kw(Keyword::False),
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Str(_) => self.literal(),
            ExprKind::List(items) => self.listed(
                TokenKind::LBracket,
                |p| p.items(items, &mut |p: &mut Self, e: &Expr| p.expr(e, Pos::Value)),
                TokenKind::RBracket,
            ),
            ExprKind::Map(entries) => {
                let empty = entries.is_empty();
                let (open_lead, open) = self.take(TokenKind::LBrace)?;
                let inner = self.items(entries, &mut |p: &mut Self, entry: &MapEntry| {
                    // a bare `{` is not a key: a map literal or a block needs parentheses
                    let key = p.expr(&entry.key, Pos::Tail)?;
                    let colon = p.tok(&TokenKind::Colon)?;
                    // the value stands on the line of its key when it fits there, and on the
                    // line below, indented, when it does not
                    let value = p.value(|p| p.expr(&entry.value, Pos::Value))?;
                    Ok(Doc::concat(vec![key, colon, value]))
                })?;
                let (lead, close) = self.take(TokenKind::RBrace)?;
                // an empty map is `{ }`, with a space, as it is written
                let map = if empty {
                    Doc::concat(vec![open, Doc::space(), lead, close])
                } else {
                    Self::brackets(open, inner, Doc::concat(vec![lead, Doc::close(close)]))
                };
                Ok(Doc::concat(vec![open_lead, map]))
            }
            ExprKind::Ident(ident) => self.tok(&TokenKind::Ident(ident.name.clone())),
            ExprKind::Unary { op, operand } => {
                let operator = self.tok(&unary_kind(*op))?;
                // two `-` in a row are parted, so that they are not read as one mark
                let part = if matches!(
                    (op, &operand.kind),
                    (UnOp::Neg, ExprKind::Unary { op: UnOp::Neg, .. })
                ) {
                    Doc::space()
                } else {
                    Doc::nothing()
                };
                let operand = self.expr(operand, Pos::Unary)?;
                Ok(Doc::concat(vec![operator, part, operand]))
            }
            ExprKind::Binary { .. } => self.chain(e),
            ExprKind::Call { callee, args } => {
                let callee = self.expr(callee, Pos::Receiver)?;
                let args = self.listed(
                    TokenKind::LParen,
                    |p| p.items(args, &mut |p: &mut Self, e: &Expr| p.expr(e, Pos::Value)),
                    TokenKind::RParen,
                )?;
                Ok(Doc::concat(vec![callee, args]))
            }
            ExprKind::Field { recv, name } => {
                let recv = self.expr(recv, Pos::Receiver)?;
                let dot = self.tok(&TokenKind::Dot)?;
                let name = self.ident(name)?;
                Ok(Doc::concat(vec![recv, dot, name]))
            }
            ExprKind::Index { recv, index } => {
                let recv = self.expr(recv, Pos::Receiver)?;
                // the comments before the `[` go before the index, outside the group
                let (open_lead, open) = self.take(TokenKind::LBracket)?;
                let index = self.expr(index, Pos::Value)?;
                let close = self.tok(&TokenKind::RBracket)?;
                Ok(Doc::concat(vec![
                    recv,
                    open_lead,
                    Doc::group(vec![
                        open,
                        Doc::nest(FMT_INDENT, vec![Doc::soft_line(), index]),
                        Doc::soft_line(),
                        close,
                    ]),
                ]))
            }
            ExprKind::Closure(c) => {
                let params = self.closure_params(&c.params)?;
                let mut parts = vec![params];
                if let Some(ret) = &c.ret {
                    parts.push(Doc::space());
                    parts.push(self.tok(&TokenKind::Arrow)?);
                    parts.push(Doc::space());
                    parts.push(self.type_expr(ret)?);
                }
                parts.push(Doc::space());
                match &c.body {
                    Body::Block(block) => parts.push(self.block(block)?),
                    // a block in parentheses here is an expression, not the body's block
                    Body::Expr(e) => parts.push(self.expr(e, Pos::Tail)?),
                }
                Ok(Doc::concat(parts))
            }
            ExprKind::Ascribe { expr, ty } => {
                // the comments before the `(` go before the ascription, outside the group
                let (open_lead, open) = self.take(TokenKind::LParen)?;
                let expr = self.expr(expr, Pos::Value)?;
                let colon = self.tok(&TokenKind::Colon)?;
                let ty = self.type_expr(ty)?;
                let close = self.tok(&TokenKind::RParen)?;
                Ok(Doc::concat(vec![
                    open_lead,
                    Doc::group(vec![
                        open,
                        Doc::nest(
                            FMT_INDENT,
                            vec![Doc::soft_line(), expr, colon, Doc::space(), ty],
                        ),
                        Doc::soft_line(),
                        close,
                    ]),
                ]))
            }
            ExprKind::If(iff) => self.if_expr(iff),
            ExprKind::Match(m) => self.match_expr(m),
            ExprKind::Loop(l) => self.loop_expr(l),
            ExprKind::Block(block) => self.block(block),
            ExprKind::Return(value) => {
                let kw = self.kw(Keyword::Return)?;
                let Some(value) = value else {
                    return Ok(kw);
                };
                let value = self.expr(value, Pos::Value)?;
                Ok(Doc::concat(vec![kw, Doc::space(), value]))
            }
            ExprKind::Break => self.kw(Keyword::Break),
            ExprKind::Continue => self.kw(Keyword::Continue),
        }
    }

    /// A chain of operators: `a + b - c`. The operators stand at the end of the line
    /// when it breaks, and what follows them is indented.
    ///
    /// A comment in the chain ends what the chain decides about the lines, so that the
    /// chain decides the same from the comment wherever formatting put it: trailing the
    /// line of the operator, at the start of the line of the operand, or in the middle of
    /// a line. Measured over a comment, the chain would break its lines one way and, the
    /// time after, when the comment is found on a line of its own, another.
    ///
    /// * Before an operator, the comment and what follows it are a lead of its own.
    /// * Before an operand, the line break of the operator belongs with the comment: the
    ///   break, the comments and the operand are one lead, which is broken only when all
    ///   of that does not fit on the line. The code after the comments is a lead of its
    ///   own too, measured from the line the comments leave.
    ///
    /// Each lead is measured from the line it is written on, as the rendering writes it.
    ///
    /// * Before an operator, a line break comes before the comment. It is taken, with the
    ///   comment and the operator, to the line below when the line up to the operator does
    ///   not fit: the operator stands at the end of its line, and a comment before it goes
    ///   nowhere else. What follows the operator is then a lead of its own, which takes the
    ///   line below when the comment, the operator and the operand do not fit on one line.
    fn chain(&mut self, e: &Expr) -> R<Doc> {
        let ExprKind::Binary { op, .. } = &e.kind else {
            return self.expr(e, Pos::Value);
        };
        let mut rest = Vec::new();
        // where in `rest` a lead of its own begins, the earliest first
        let mut after = Vec::new();
        let first = self.chain_lhs(e, op.binding_power(), &mut rest, &mut after)?;
        // the last of them is inside none: each takes in the leads that follow it
        while let Some(at) = after.pop() {
            let tail = rest.split_off(at);
            rest.push(Doc::lead(tail));
        }
        Ok(Doc::lead(vec![first, Doc::nest(FMT_INDENT, rest)]))
    }

    /// The leftmost operand of a chain whose top operator has binding power `bp`, with
    /// the operators and operands after it in `out`, and in `after` where each lead of
    /// its own begins. What the left operand of the chain puts in `out` comes first
    /// there, so the places marked for it are the right ones in `out`.
    fn chain_lhs(
        &mut self,
        e: &Expr,
        bp: u8,
        out: &mut Vec<Doc>,
        after: &mut Vec<usize>,
    ) -> R<Doc> {
        let ExprKind::Binary { op, lhs, rhs } = &e.kind else {
            return self.expr(e, Pos::Left(bp));
        };
        // `a + b - c` is one chain; `(a + b) * c` is not, and no comparison chains
        let flat = matches!(&lhs.kind, ExprKind::Binary { op: lop, .. } if lop.binding_power() == bp && op.chains());
        let first = if flat {
            // the left operand of a chain is written without parentheses
            self.skip_parentheses(false)?;
            let mut inner = Vec::new();
            let first = self.chain_lhs(lhs, bp, &mut inner, after)?;
            // the left operand ends here, and with it the pairs that wrap it
            self.take_closers()?;
            let (before, inner_after) = self.collect_pairs(lhs.id);
            inner.extend(inner_after);
            out.extend(inner);
            Doc::concat(vec![Doc::concat(before), first])
        } else {
            self.expr(lhs, Pos::Left(op.binding_power()))?
        };
        let pos = Pos::Right(op.binding_power());
        out.push(Doc::space());
        // A comment before the operator goes to the line below only with the operator,
        // which stands at the end of its line. The line break before the comments, the
        // comments and the operator are one lead: it breaks before the comment when the
        // line up to the operator does not fit. What follows the operator is marked below
        // as a lead of its own, measured from the line the break made, as it is written.
        let comments = self.leads(2)?;
        let operator = self.tok(&binary_kind(*op))?;
        let commented = !matches!(comments, Doc::Nothing);
        if commented {
            out.push(Doc::line());
            after.push(out.len().saturating_sub(1));
            out.push(comments);
        }
        out.push(operator);
        let line = out.len();
        out.push(Doc::line());
        // The comments before an operand that is written in parentheses again stay in
        // them: a line break there is the group of the parentheses' own.
        let mut parted = false;
        if !needs_parens(rhs, pos) {
            let comments = match self.soft_leads(2)? {
                Lead::None => Doc::nothing(),
                Lead::Ends(comments) | Lead::Parted(comments) => comments,
            };
            parted = !matches!(comments, Doc::Nothing);
            if parted {
                // the line break of the operator and what follows it: a lead
                after.push(line);
                // the comments and the operand: a lead inside. Measured from the line the
                // break around it made, a comment that fits on the line of the operator
                // stays there and ends it, as one before a value after `=` does
                after.push(out.len());
                out.push(comments);
                // and the operand, with what follows it in the chain: a lead inside that
                after.push(out.len());
            }
        }
        // After a comment before the operator, what follows the operator is a lead of its
        // own: the operand takes the line below when the comment, the operator and it do
        // not fit on one line, as that line is written. Part of the lead around the
        // comment, it would go to the line below whenever that lead breaks for the
        // comment, and stay whenever a comment that opens the line leaves the lead whole.
        if commented && !parted {
            after.push(line);
        }
        out.push(self.expr(rhs, pos)?);
        if commented {
            after.push(out.len());
        }
        Ok(first)
    }

    /// `|a: T, b|`, or `||`: a list like one in brackets, on one line when it fits and one
    /// parameter to a line when it does not. It breaks by itself: were its line breaks
    /// those of the group around it, a line that is too long would be charged to that
    /// group, and formatting once more would find the parameters on lines of their own
    /// and charge nothing. The comments before the opening `|` are written before the
    /// list, outside its group, as those before an opening bracket.
    fn closure_params(&mut self, params: &[ClosureParam]) -> R<Doc> {
        if *self.peek()? == TokenKind::OrOr {
            return self.tok(&TokenKind::OrOr);
        }
        let (open_lead, open) = self.take(TokenKind::Pipe)?;
        let inner = self.items(params, &mut |p: &mut Self, param: &ClosureParam| {
            let name = p.ident(&param.name)?;
            let Some(ty) = &param.ty else {
                return Ok(name);
            };
            let colon = p.tok(&TokenKind::Colon)?;
            let ty = p.type_expr(ty)?;
            Ok(Doc::concat(vec![name, colon, Doc::space(), ty]))
        })?;
        let close = self.tok(&TokenKind::Pipe)?;
        let list = match inner {
            None => Doc::concat(vec![open, close]),
            Some(parts) => Doc::group(vec![open, Doc::nest(FMT_INDENT, parts), Doc::close(close)]),
        };
        if matches!(open_lead, Doc::Nothing) {
            Ok(list)
        } else {
            Ok(Doc::concat(vec![open_lead, list]))
        }
    }

    fn if_expr(&mut self, iff: &IfExpr) -> R<Doc> {
        let kw = self.kw(Keyword::If)?;
        // the condition stands before the `{` of the block: nothing may take that for its own
        let cond = self.expr(&iff.cond, Pos::Tail)?;
        let then = self.block(&iff.then)?;
        let mut doc = Doc::concat(vec![kw, Doc::space(), cond, Doc::space(), then]);
        if let Some(els) = &iff.els {
            let else_kw = self.kw(Keyword::Else)?;
            let right = match &els.kind {
                ExprKind::If(_) => Doc::concat(vec![Doc::space(), self.expr(els, Pos::Value)?]),
                ExprKind::Block(block) => Doc::concat(vec![Doc::space(), self.block(block)?]),
                _ => {
                    return Err(Self::internal(
                        "an `ehwaz` that is neither a block nor an `isaz`",
                    ));
                }
            };
            doc = Doc::concat(vec![doc, Doc::space(), else_kw, right]);
        }
        Ok(doc)
    }

    fn match_expr(&mut self, m: &MatchExpr) -> R<Doc> {
        let kw = self.kw(Keyword::Match)?;
        // the arms follow in a block of their own: a `{` after the value would be taken for it
        let scrutinee = self.expr(&m.scrutinee, Pos::Tail)?;
        let body = self.braced(|p| {
            let mut parts = vec![Doc::newlines(1)];
            for (i, arm) in m.arms.iter().enumerate() {
                if i > 0 {
                    parts.push(p.comma_if_present()?);
                    parts.push(p.take_trailing_comments()?);
                    parts.push(Doc::newlines(1));
                }
                parts.push(p.led(2, |p| p.arm(arm))?);
            }
            // a comma after the last arm is kept when the source had one
            parts.push(p.comma_if_present()?);
            Ok(parts)
        })?;
        Ok(Doc::concat(vec![
            kw,
            Doc::space(),
            scrutinee,
            Doc::space(),
            body,
        ]))
    }

    fn arm(&mut self, arm: &Arm) -> R<Doc> {
        let pat = self.pattern(&arm.pat)?;
        let arrow = self.tok(&TokenKind::FatArrow)?;
        // the body on the line of the arrow when it fits, below it indented when it does not
        let body = self.value(|p| p.expr(&arm.body, Pos::ArmBody))?;
        Ok(Doc::concat(vec![pat, Doc::space(), arrow, body]))
    }

    fn loop_expr(&mut self, l: &LoopExpr) -> R<Doc> {
        let kw = self.kw(Keyword::Loop)?;
        let mut parts = vec![kw, Doc::space()];
        match &l.kind {
            LoopKind::Forever => {}
            // `raido { … }` is the endless loop: a condition that starts with `{` needs parentheses
            LoopKind::While(cond) => {
                parts.push(self.expr(cond, Pos::Tail)?);
                parts.push(Doc::space());
            }
            LoopKind::ForEach { var, iter } => {
                parts.push(self.bind_target(var)?);
                parts.push(Doc::space());
                parts.push(self.kw(Keyword::In)?);
                parts.push(Doc::space());
                parts.push(self.expr(iter, Pos::Tail)?);
                parts.push(Doc::space());
            }
        }
        parts.push(self.block(&l.body)?);
        Ok(Doc::concat(parts))
    }

    // ---- patterns ---------------------------------------------------------------------

    fn pattern(&mut self, pat: &Pat) -> R<Doc> {
        // no parentheses are ever skipped here: the only pattern in parentheses is `()`
        let inner = match &pat.kind {
            PatKind::Wild => self.tok(&TokenKind::Underscore),
            PatKind::Bind(ident) => self.ident(ident),
            PatKind::Lit(Lit::Unit) => {
                let open = self.tok(&TokenKind::LParen)?;
                let close = self.tok(&TokenKind::RParen)?;
                Ok(Doc::concat(vec![open, close]))
            }
            PatKind::Lit(Lit::Bool(true)) => self.kw(Keyword::True),
            PatKind::Lit(Lit::Bool(false)) => self.kw(Keyword::False),
            // the token says whether a `-` is written, not the value: `-0` is one too
            PatKind::Lit(Lit::Int(_) | Lit::Float(_)) => {
                if self.at(&TokenKind::Minus) {
                    self.negative_literal()
                } else {
                    self.literal()
                }
            }
            PatKind::Lit(Lit::Str(_)) => self.literal(),
            PatKind::Ctor { name, args } => {
                let name = self.ident(name)?;
                let args = self.listed(
                    TokenKind::LParen,
                    |p| p.items(args, &mut |p: &mut Self, pat: &Pat| p.pattern(pat)),
                    TokenKind::RParen,
                )?;
                Ok(Doc::concat(vec![name, args]))
            }
        }?;
        Ok(inner)
    }

    fn negative_literal(&mut self) -> R<Doc> {
        let minus = self.tok(&TokenKind::Minus)?;
        let number = self.literal()?;
        Ok(Doc::concat(vec![minus, number]))
    }
}

/// The token of a unary operator.
fn unary_kind(op: UnOp) -> TokenKind {
    match op {
        UnOp::Neg => TokenKind::Minus,
        UnOp::Not => TokenKind::Bang,
    }
}

/// The token of a binary operator.
fn binary_kind(op: BinOp) -> TokenKind {
    match op {
        BinOp::Or => TokenKind::OrOr,
        BinOp::And => TokenKind::AndAnd,
        BinOp::Eq => TokenKind::EqEq,
        BinOp::Ne => TokenKind::NotEq,
        BinOp::Lt => TokenKind::Lt,
        BinOp::Le => TokenKind::Le,
        BinOp::Gt => TokenKind::Gt,
        BinOp::Ge => TokenKind::Ge,
        BinOp::Add => TokenKind::Plus,
        BinOp::Sub => TokenKind::Minus,
        BinOp::Mul => TokenKind::Star,
        BinOp::Div => TokenKind::Slash,
        BinOp::Rem => TokenKind::Percent,
    }
}
