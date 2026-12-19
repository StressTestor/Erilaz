//! The parser: recursive descent, written by hand, with no backtracking.
//!
//! It follows `SPEC.md` section 4 rule for rule. It stops at the first error and reports
//! it as one diagnostic. Nesting is limited to `max_nesting_depth`; deeper input is
//! E1002, never a stack overflow. The limit only holds on a stack that is large enough
//! for it, so the entry points that take source run on the thread of the host
//! (`erilaz_core::host`).
//!
//! A diagnostic that is caused by the input ending too early is marked incomplete, so
//! the REPL can read on instead of reporting an error.

use std::sync::Arc;

use erilaz_core::Span;
use erilaz_core::diag::{Code, Diagnostic};
use erilaz_core::host::with_host_stack;
use erilaz_core::limits::MAX_NESTING_DEPTH;
use erilaz_core::runes::Keyword;
use erilaz_lexer::{Token, TokenKind};

use crate::ast::*;

/// Parse the tokens of a file. `tokens` is the output of the lexer, ending with `Eof`.
///
/// A source near the nesting limit needs the stack of the host to parse; see
/// `erilaz_core::host`. [`parse_source`] provides it.
pub fn parse(tokens: &[Token]) -> Result<Chunk, Diagnostic> {
    Parser::new(tokens).chunk(Ctx::TopFile)
}

/// Parse the tokens of one entry of the REPL. A trailing expression without `;` is the
/// entry's value, and the last statement may do without its `;`.
///
/// Needs the stack of the host for input near the nesting limit, like [`parse`].
pub fn parse_chunk(tokens: &[Token]) -> Result<Chunk, Diagnostic> {
    Parser::new(tokens).chunk(Ctx::TopRepl)
}

/// Lex and parse a file, on the thread with the stack of the host: a source at the
/// limits is E1002, never a stack overflow.
pub fn parse_source(src: &[u8]) -> Result<Chunk, Diagnostic> {
    with_host_stack(|| lex_and_parse(src)).unwrap_or_else(|failure| Err(failure.diagnostic()))
}

/// Lex and parse one entry of the REPL, on the thread with the stack of the host.
pub fn parse_chunk_source(src: &[u8]) -> Result<Chunk, Diagnostic> {
    with_host_stack(|| lex_and_parse_chunk(src)).unwrap_or_else(|failure| Err(failure.diagnostic()))
}

/// Lex and parse a file on the stack of the caller, for a driver that already runs
/// inside [`with_host_stack`].
pub fn lex_and_parse(src: &[u8]) -> Result<Chunk, Diagnostic> {
    let tokens = erilaz_lexer::lex(src)?;
    parse(&tokens)
}

/// Lex and parse one entry of the REPL on the stack of the caller.
pub fn lex_and_parse_chunk(src: &[u8]) -> Result<Chunk, Diagnostic> {
    let tokens = erilaz_lexer::lex(src)?;
    parse_chunk(&tokens)
}

/// Where a statement sequence ends, and what is allowed in it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctx {
    /// Inside braces. The sequence ends at `}`, and its last expression may be its value.
    Block,
    /// The top level of a file. The sequence ends at the end of the input.
    TopFile,
    /// A REPL entry. Like a file, but a last expression is shown and `;` is optional.
    TopRepl,
}

/// A statement that is parsed but not yet terminated.
enum Pending {
    Let(LetStmt),
    Assign(AssignStmt),
    Expr(Expr),
}

/// How a statement ended.
enum Done {
    /// A statement.
    Stmt(Stmt),
    /// The value of the sequence: an expression without `;` at its very end.
    Tail(Expr),
}

/// What follows an atom: `(`, `[` or `.`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Postfix {
    /// `callee(args)`
    Call,
    /// `recv[index]`
    Index,
    /// `recv.name`
    Field,
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    depth: u32,
    next_id: u32,
    spans: Vec<Span>,
    /// The node that came out of the last pair of parentheses, if it is still the
    /// outermost node. Parentheses add no node, so this is how `(\x) = 1` is told from `\x = 1`.
    parened: Option<NodeId>,
    /// The parentheses that made no node, with the expression each wraps.
    parens: Vec<Paren>,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Parser<'a> {
        Parser {
            tokens,
            pos: 0,
            depth: 0,
            next_id: 0,
            spans: Vec::new(),
            parened: None,
            parens: Vec::new(),
        }
    }

    // ---- tokens -------------------------------------------------------------------

    fn peek(&self) -> &TokenKind {
        self.tokens
            .get(self.pos)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn peek_at(&self, ahead: usize) -> &TokenKind {
        self.tokens
            .get(self.pos.saturating_add(ahead))
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn at(&self, kind: &TokenKind) -> bool {
        self.peek() == kind
    }

    fn at_keyword(&self, kw: Keyword) -> bool {
        matches!(self.peek(), TokenKind::Keyword(k) if *k == kw)
    }

    /// The span of the current token.
    fn span(&self) -> Span {
        self.tokens
            .get(self.pos)
            .map(|t| t.span)
            .unwrap_or_default()
    }

    /// The span of the last token that was consumed.
    fn prev(&self) -> Span {
        self.tokens
            .get(self.pos.saturating_sub(1))
            .map(|t| t.span)
            .unwrap_or_default()
    }

    /// The current token was consumed: `start` is where the construct began.
    fn since(&self, start: Span) -> Span {
        start.join(self.prev())
    }

    /// Move on. The `Eof` token is never passed.
    fn bump(&mut self) {
        if self.pos < self.tokens.len().saturating_sub(1) {
            self.pos = self.pos.saturating_add(1);
        }
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: TokenKind, what: &str) -> Result<Span, Diagnostic> {
        if self.at(&kind) {
            let span = self.span();
            self.bump();
            Ok(span)
        } else {
            Err(self.expected(what))
        }
    }

    // ---- diagnostics --------------------------------------------------------------

    fn expected(&self, what: &str) -> Diagnostic {
        let found = self.peek();
        let mut d = Diagnostic::error(
            Code::E1001,
            format!("expected {what}, found {}", found.describe()),
            self.span(),
        );
        if *found == TokenKind::Eof {
            d = d.incomplete();
        }
        if *found == TokenKind::Assign {
            d = d.note(
                "an assignment is a statement: it cannot be part of an expression".to_string(),
            );
        }
        d
    }

    fn error(&self, code: Code, message: String, span: Span) -> Diagnostic {
        let mut d = Diagnostic::error(code, message, span);
        if *self.peek() == TokenKind::Eof {
            d = d.incomplete();
        }
        d
    }

    // ---- nodes --------------------------------------------------------------------

    /// Give a node its id and record where it is.
    fn node(&mut self, span: Span) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        self.spans.push(span);
        id
    }

    fn mk_expr(&mut self, span: Span, kind: ExprKind) -> Expr {
        Expr {
            id: self.node(span),
            kind,
        }
    }

    fn span_of(&self, id: NodeId) -> Span {
        self.spans.get(id.0 as usize).copied().unwrap_or_default()
    }

    /// Count one level of nesting. Called for every expression, pattern and type the
    /// parser descends into. The other place that counts is `link`.
    fn enter(&mut self) -> Result<(), Diagnostic> {
        if self.depth >= MAX_NESTING_DEPTH {
            return Err(self.too_deep());
        }
        self.depth = self.depth.saturating_add(1);
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// Count the `links`th link of a chain of operators, calls, indexes or fields. A
    /// chain is parsed in one frame, but it builds a tree as deep as the chain, and the
    /// formatter, the checker and the interpreter all walk down that tree.
    fn link(&mut self, links: u32) -> Result<(), Diagnostic> {
        if self.depth.saturating_add(links) >= MAX_NESTING_DEPTH {
            return Err(self.too_deep());
        }
        Ok(())
    }

    fn too_deep(&self) -> Diagnostic {
        Diagnostic::error(
            Code::E1002,
            format!(
                "nesting is too deep: more than {MAX_NESTING_DEPTH} levels of expressions, brackets, blocks, patterns, types and operators"
            ),
            self.span(),
        )
    }

    // ---- statements ----------------------------------------------------------------

    fn chunk(&mut self, ctx: Ctx) -> Result<Chunk, Diagnostic> {
        let (tops, tail) = self.seq(ctx, None)?;
        // a `(` is noted when its `)` closes it, so the inner of two nested pairs comes
        // first: the table is sorted here, as `Chunk::parens` promises
        let mut parens = std::mem::take(&mut self.parens);
        parens.sort_unstable_by_key(|paren| paren.open);
        parens.dedup_by_key(|paren| paren.open);
        Ok(Chunk {
            tops,
            tail,
            spans: std::mem::take(&mut self.spans),
            parens,
        })
    }

    /// Statements until the end of the sequence. Items are allowed at the top level.
    /// `first` is a statement that is parsed already, without its end.
    fn seq(
        &mut self,
        ctx: Ctx,
        first: Option<Pending>,
    ) -> Result<(Vec<Top>, Option<Box<Expr>>), Diagnostic> {
        let mut tops = Vec::new();
        let mut tail = None;
        let mut first = first;
        loop {
            if let Some(pending) = first.take() {
                match self.finish(pending, ctx)? {
                    Done::Stmt(stmt) => tops.push(Top::Stmt(stmt)),
                    Done::Tail(expr) => tail = Some(Box::new(expr)),
                }
                continue;
            }
            match self.peek() {
                TokenKind::RBrace if ctx == Ctx::Block => break,
                TokenKind::Eof => {
                    if ctx == Ctx::Block {
                        return Err(self.expected("`}` to close the block"));
                    }
                    break;
                }
                TokenKind::Keyword(Keyword::Fn | Keyword::Struct | Keyword::Enum) => {
                    if ctx == Ctx::Block {
                        return Err(self.error(
                            Code::E1005,
                            "a function, struct or enum is declared only at the top level"
                                .to_string(),
                            self.span(),
                        ));
                    }
                    tops.push(Top::Item(self.item()?));
                }
                _ => {
                    let pending = self.statement()?;
                    match self.finish(pending, ctx)? {
                        Done::Stmt(stmt) => tops.push(Top::Stmt(stmt)),
                        Done::Tail(expr) => tail = Some(Box::new(expr)),
                    }
                }
            }
        }
        Ok((tops, tail))
    }

    /// `{ … }`. The value of the block is its last expression when that has no `;`.
    fn block(&mut self) -> Result<Block, Diagnostic> {
        let start = self.expect(TokenKind::LBrace, "`{`")?;
        self.block_rest(start, None)
    }

    /// A block after its `{` is consumed, up to and including its `}`.
    fn block_rest(&mut self, start: Span, first: Option<Pending>) -> Result<Block, Diagnostic> {
        let (tops, tail) = self.seq(Ctx::Block, first)?;
        let end = self.expect(TokenKind::RBrace, "`}` to close the block")?;
        let stmts = tops
            .into_iter()
            .filter_map(|top| match top {
                Top::Stmt(stmt) => Some(stmt),
                Top::Item(_) => None,
            })
            .collect();
        let span = start.join(end);
        Ok(Block {
            id: self.node(span),
            stmts,
            tail,
        })
    }

    /// One statement, without its end.
    fn statement(&mut self) -> Result<Pending, Diagnostic> {
        if self.at(&TokenKind::LBrace) {
            return Err(self.error(
                Code::E1001,
                "a statement may not start with `{`: a map literal must be bound, passed, returned or parenthesized".to_string(),
                self.span(),
            ));
        }
        if self.at_keyword(Keyword::Let) {
            return self.let_stmt().map(Pending::Let);
        }
        let expr = self.expr()?;
        if self.at(&TokenKind::Assign) {
            if !is_place(&expr) || self.parened == Some(expr.id) {
                return Err(self.not_a_place(&expr));
            }
            self.bump();
            let value = self.expr()?;
            let span = self.span_of(expr.id).join(self.span_of(value.id));
            Ok(Pending::Assign(AssignStmt {
                id: self.node(span),
                target: expr,
                value,
            }))
        } else {
            Ok(Pending::Expr(expr))
        }
    }

    /// E1004 for what cannot be assigned to.
    fn not_a_place(&self, expr: &Expr) -> Diagnostic {
        let mut d = Diagnostic::error(
            Code::E1004,
            "this is not a place a value can be stored in: assign to a name, a field of one, or an element of one".to_string(),
            self.span_of(expr.id),
        );
        if self.parened == Some(expr.id) {
            d = d.note("a name in parentheses is not a place: remove the parentheses".to_string());
        }
        d
    }

    /// The end of a statement: `;`, or a block-form expression without it, or the value
    /// of the sequence.
    fn finish(&mut self, pending: Pending, ctx: Ctx) -> Result<Done, Diagnostic> {
        let block_form = matches!(&pending, Pending::Expr(e) if e.is_block_form());
        let as_stmt = |p: Pending, semi: Semicolon| match p {
            Pending::Let(let_stmt) => Stmt::Let(Box::new(let_stmt)),
            Pending::Assign(assign) => Stmt::Assign(Box::new(assign)),
            Pending::Expr(e) => Stmt::Expr(Box::new(e), semi),
        };
        if self.eat(&TokenKind::Semi) {
            let stmt = as_stmt(pending, Semicolon::Present);
            // A binding or an assignment spans its `;`. An expression keeps its own span.
            let id = match &stmt {
                Stmt::Let(l) => Some(l.id),
                Stmt::Assign(a) => Some(a.id),
                Stmt::Expr(_, _) => None,
            };
            let end = self.prev();
            if let Some(span) = id.and_then(|id| self.spans.get_mut(id.0 as usize)) {
                *span = span.join(end);
            }
            return Ok(Done::Stmt(stmt));
        }
        let at_end = match ctx {
            Ctx::Block => self.at(&TokenKind::RBrace),
            Ctx::TopFile | Ctx::TopRepl => self.at(&TokenKind::Eof),
        };
        if at_end {
            return match (ctx, pending) {
                (Ctx::Block, Pending::Expr(e)) => Ok(Done::Tail(e)),
                (Ctx::TopRepl, Pending::Expr(e)) => Ok(Done::Tail(e)),
                (Ctx::TopRepl, other) => Ok(Done::Stmt(as_stmt(other, Semicolon::Absent))),
                (Ctx::TopFile, Pending::Expr(e)) if block_form => {
                    Ok(Done::Stmt(Stmt::Expr(Box::new(e), Semicolon::Absent)))
                }
                (Ctx::TopFile, _) | (Ctx::Block, _) => {
                    Err(self.expected("`;` after the statement"))
                }
            };
        }
        if block_form {
            return Ok(Done::Stmt(as_stmt(pending, Semicolon::Absent)));
        }
        Err(self.expected("`;` after the statement"))
    }

    /// `laukaz [uruz] name [: type] = value`
    fn let_stmt(&mut self) -> Result<LetStmt, Diagnostic> {
        let start = self.span();
        self.bump();
        let mutable = self.eat(&TokenKind::Keyword(Keyword::Mut));
        let target = if self.at(&TokenKind::Underscore) {
            self.bump();
            if mutable {
                return Err(self.error(
                    Code::E1001,
                    "`_` drops its value and cannot be `uruz`".to_string(),
                    start,
                ));
            }
            BindTarget::Wild(self.node(self.prev()))
        } else {
            BindTarget::Name(self.ident("a name to bind")?)
        };
        let ty = if self.eat(&TokenKind::Colon) {
            Some(self.type_expr()?)
        } else {
            None
        };
        self.expect(TokenKind::Assign, "`=` and a value")?;
        let value = self.expr()?;
        let span = self.since(start);
        Ok(LetStmt {
            id: self.node(span),
            mutable,
            target,
            ty,
            value,
        })
    }

    // ---- declarations --------------------------------------------------------------

    fn item(&mut self) -> Result<Item, Diagnostic> {
        let start = self.span();
        match *self.peek() {
            TokenKind::Keyword(Keyword::Fn) => {
                self.bump();
                let name = self.ident("a name for the function")?;
                self.expect(TokenKind::LParen, "`(`")?;
                let params = self.comma_list(&TokenKind::RParen, |p| {
                    let name = p.ident("a parameter name")?;
                    p.expect(TokenKind::Colon, "`:` and the type of the parameter")?;
                    let ty = p.type_expr()?;
                    Ok(Param { name, ty })
                })?;
                self.expect(TokenKind::RParen, "`)`")?;
                self.expect(TokenKind::Arrow, "`->` and the return type of the function")?;
                let ret = self.type_expr()?;
                let body = self.block()?;
                let span = self.since(start);
                Ok(Item::Fn(Arc::new(FnDecl {
                    id: self.node(span),
                    name,
                    params,
                    ret,
                    body,
                })))
            }
            TokenKind::Keyword(Keyword::Struct) => {
                self.bump();
                let name = self.ident("a name for the struct")?;
                self.expect(TokenKind::LBrace, "`{`")?;
                let fields = self.comma_list(&TokenKind::RBrace, |p| {
                    let name = p.ident("a field name")?;
                    p.expect(TokenKind::Colon, "`:` and the type of the field")?;
                    let ty = p.type_expr()?;
                    Ok(FieldDecl { name, ty })
                })?;
                let end = self.expect(TokenKind::RBrace, "`}`")?;
                let span = start.join(end);
                Ok(Item::Struct(Arc::new(StructDecl {
                    id: self.node(span),
                    name,
                    fields,
                })))
            }
            _ => {
                self.bump();
                let name = self.ident("a name for the enum")?;
                self.expect(TokenKind::LBrace, "`{`")?;
                let variants = self.comma_list(&TokenKind::RBrace, |p| {
                    let name = p.ident("a variant name")?;
                    let payload = if p.eat(&TokenKind::LParen) {
                        let types = p.comma_list(&TokenKind::RParen, |p| p.type_expr())?;
                        p.expect(TokenKind::RParen, "`)` after the payload of the variant")?;
                        types
                    } else {
                        Vec::new()
                    };
                    Ok(VariantDecl { name, payload })
                })?;
                let end = self.expect(TokenKind::RBrace, "`}`")?;
                let span = start.join(end);
                Ok(Item::Enum(Arc::new(EnumDecl {
                    id: self.node(span),
                    name,
                    variants,
                })))
            }
        }
    }

    /// `item { "," item } [ "," ]` up to `closer`, which is not consumed. The parser is
    /// passed as a parameter so that the item can be any kind.
    fn comma_list<T>(
        &mut self,
        closer: &TokenKind,
        mut one: impl FnMut(&mut Self) -> Result<T, Diagnostic>,
    ) -> Result<Vec<T>, Diagnostic> {
        let mut out = Vec::new();
        loop {
            if self.at(closer) {
                break;
            }
            out.push(one(self)?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        Ok(out)
    }

    fn ident(&mut self, what: &str) -> Result<Ident, Diagnostic> {
        match self.peek().clone() {
            TokenKind::Ident(name) => {
                let span = self.span();
                self.bump();
                Ok(Ident {
                    id: self.node(span),
                    name,
                })
            }
            TokenKind::Keyword(kw) => {
                let found = self.span();
                Err(Diagnostic::error(
                    Code::E1001,
                    format!(
                        "expected {what}, found the keyword `{}` ({})",
                        kw.alias(),
                        kw.rune()
                    ),
                    found,
                )
                .note("the rune of a keyword is unavailable for a one-rune name".to_string()))
            }
            _ => Err(self.expected(what)),
        }
    }

    // ---- expressions ----------------------------------------------------------------

    /// Does a new expression begin here?
    fn can_start_expr(&self) -> bool {
        matches!(
            self.peek(),
            TokenKind::Int(_)
                | TokenKind::Float(_)
                | TokenKind::Str(_)
                | TokenKind::Ident(_)
                | TokenKind::Keyword(
                    Keyword::True | Keyword::False | Keyword::If | Keyword::Match | Keyword::Loop
                )
                | TokenKind::LParen
                | TokenKind::LBracket
                | TokenKind::LBrace
                | TokenKind::Pipe
                | TokenKind::OrOr
                | TokenKind::Minus
                | TokenKind::Bang
        )
    }

    /// An expression: `gebo`, `berkanan`, `kauna`, or an operator expression.
    fn expr(&mut self) -> Result<Expr, Diagnostic> {
        let start = self.span();
        match self.peek() {
            TokenKind::Keyword(Keyword::Return) => {
                self.bump();
                let value = if self.can_start_expr() {
                    Some(Box::new(self.expr()?))
                } else {
                    None
                };
                Ok(self.mk_expr(self.since(start), ExprKind::Return(value)))
            }
            TokenKind::Keyword(Keyword::Break) => {
                self.bump();
                Ok(self.mk_expr(start, ExprKind::Break))
            }
            TokenKind::Keyword(Keyword::Continue) => {
                self.bump();
                Ok(self.mk_expr(start, ExprKind::Continue))
            }
            _ => self.expr_bp(0),
        }
    }

    /// Precedence climbing. `min_bp` is the lowest binding power that still extends
    /// this expression: for the right side of `+` it is one above `+`, which stops the
    /// right side at a `*` only after that `*` is consumed.
    ///
    /// This is one of the three places that count a level of nesting, with `pat` and
    /// `type_expr`. Every recursion of the parser goes through one of them, so the depth
    /// is the whole of it.
    fn expr_bp(&mut self, min_bp: u8) -> Result<Expr, Diagnostic> {
        self.enter()?;
        let first = self.atom_or_unary()?;
        let mut lhs = self.postfix_ops(first)?;
        let mut links: u32 = 0;
        while let Some((op, bp)) = binary_op(self.peek()) {
            // an operator that binds less tightly than the context ends this expression
            if bp < min_bp {
                break;
            }
            self.link(links)?;
            links = links.saturating_add(1);
            let start = self.span_of(lhs.id);
            self.bump();
            let rhs = self.expr_bp(bp.saturating_add(1))?;
            lhs = self.mk_expr(
                start.join(self.span_of(rhs.id)),
                ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
            );
            // A comparison does not chain: `a < b < c` is an error, not `a < (b < c)`.
            if bp == bp::CMP && binary_op(self.peek()).is_some_and(|(_, next)| next == bp::CMP) {
                return Err(self.error(
                    Code::E1001,
                    "a comparison does not chain: `a < b < c` is not an expression. Join two comparisons with `&&`".to_string(),
                    self.span(),
                ));
            }
        }
        self.leave();
        Ok(lhs)
    }

    /// What an expression starts with: a unary operator and its operand, or an atom.
    /// A chain of unary operators costs this one frame per level.
    fn atom_or_unary(&mut self) -> Result<Expr, Diagnostic> {
        let op = match self.peek() {
            TokenKind::Minus => UnOp::Neg,
            TokenKind::Bang => UnOp::Not,
            _ => return self.atomic(),
        };
        let start = self.span();
        self.bump();
        // unary operators bind tighter than `*` and less tightly than a postfix operator
        let operand = self.expr_bp(bp::UNARY)?;
        let span = start.join(self.span_of(operand.id));
        Ok(self.mk_expr(
            span,
            ExprKind::Unary {
                op,
                operand: Box::new(operand),
            },
        ))
    }

    /// Calls, indexes and fields after an atom. Each link builds a node around the
    /// last one, so a long chain is a deep tree and counts towards the nesting limit
    /// although it is parsed in this one frame.
    fn postfix_ops(&mut self, expr: Expr) -> Result<Expr, Diagnostic> {
        let mut expr = expr;
        if expr.is_block_form() && self.parened != Some(expr.id) {
            if matches!(
                self.peek(),
                TokenKind::LParen | TokenKind::LBracket | TokenKind::Dot
            ) {
                return Err(Diagnostic::error(
                    Code::E1001,
                    "no call, index or field applies to an `isaz`, `mannaz` or `raido` expression: put the expression in parentheses first".to_string(),
                    self.span(),
                ));
            }
            return Ok(expr);
        }
        let mut links: u32 = 0;
        loop {
            let which = match self.peek() {
                TokenKind::LParen => Postfix::Call,
                TokenKind::LBracket => Postfix::Index,
                TokenKind::Dot => Postfix::Field,
                _ => break,
            };
            self.link(links)?;
            links = links.saturating_add(1);
            let start = self.span_of(expr.id);
            expr = match which {
                Postfix::Call => {
                    self.bump();
                    let args = self.comma_list(&TokenKind::RParen, |p| p.expr())?;
                    self.expect(TokenKind::RParen, "`)`")?;
                    self.mk_expr(
                        self.since(start),
                        ExprKind::Call {
                            callee: Box::new(expr),
                            args,
                        },
                    )
                }
                Postfix::Index => {
                    self.bump();
                    let index = self.expr()?;
                    self.expect(TokenKind::RBracket, "`]`")?;
                    self.mk_expr(
                        self.since(start),
                        ExprKind::Index {
                            recv: Box::new(expr),
                            index: Box::new(index),
                        },
                    )
                }
                Postfix::Field => {
                    self.bump();
                    let name = self.ident("a field or method name after `.`")?;
                    self.mk_expr(
                        self.since(start),
                        ExprKind::Field {
                            recv: Box::new(expr),
                            name,
                        },
                    )
                }
            };
        }
        Ok(expr)
    }

    fn atomic(&mut self) -> Result<Expr, Diagnostic> {
        let start = self.span();
        match self.peek().clone() {
            TokenKind::Int(v) => {
                self.bump();
                Ok(self.mk_expr(start, ExprKind::Int(v)))
            }
            TokenKind::Float(v) => {
                self.bump();
                Ok(self.mk_expr(start, ExprKind::Float(v)))
            }
            TokenKind::Str(s) => {
                self.bump();
                Ok(self.mk_expr(start, ExprKind::Str(s)))
            }
            TokenKind::Keyword(Keyword::True) => {
                self.bump();
                Ok(self.mk_expr(start, ExprKind::Bool(true)))
            }
            TokenKind::Keyword(Keyword::False) => {
                self.bump();
                Ok(self.mk_expr(start, ExprKind::Bool(false)))
            }
            TokenKind::Keyword(Keyword::If) => self.if_expr(),
            TokenKind::Keyword(Keyword::Match) => self.match_expr(),
            TokenKind::Keyword(Keyword::Loop) => self.loop_expr(),
            TokenKind::Ident(name) => {
                self.bump();
                let id = self.node(start);
                Ok(Expr {
                    id,
                    kind: ExprKind::Ident(Ident { id, name }),
                })
            }
            TokenKind::LParen => {
                self.bump();
                if self.eat(&TokenKind::RParen) {
                    return Ok(self.mk_expr(start, ExprKind::Unit));
                }
                let expr = self.expr()?;
                if !self.eat(&TokenKind::Colon) {
                    self.expect(TokenKind::RParen, "`)`")?;
                    // A parenthesized expression is the expression itself: the tree keeps
                    // no node for the parentheses.
                    self.parened = Some(expr.id);
                    self.parens.push(Paren {
                        open: start.start,
                        wraps: expr.id,
                    });
                    return Ok(expr);
                }
                let ty = self.type_expr()?;
                self.expect(TokenKind::RParen, "`)`")?;
                Ok(self.mk_expr(
                    self.since(start),
                    ExprKind::Ascribe {
                        expr: Box::new(expr),
                        ty,
                    },
                ))
            }
            TokenKind::LBracket => {
                self.bump();
                let items = self.comma_list(&TokenKind::RBracket, |p| p.expr())?;
                self.expect(TokenKind::RBracket, "`]`")?;
                Ok(self.mk_expr(self.since(start), ExprKind::List(items)))
            }
            TokenKind::LBrace => self.braces(),
            TokenKind::Pipe | TokenKind::OrOr => self.closure(),
            _ => Err(self.expected("an expression")),
        }
    }

    /// `{ … }` where a value is expected. `{ }` is an empty map. Otherwise the first item
    /// decides, and no lookahead is needed: followed by `:` it is the key of a map entry,
    /// and anything else is the first statement of a block whose value is that of its
    /// last expression.
    fn braces(&mut self) -> Result<Expr, Diagnostic> {
        let start = self.span();
        self.bump();
        if self.eat(&TokenKind::RBrace) {
            return Ok(self.mk_expr(self.since(start), ExprKind::Map(Vec::new())));
        }
        let pending = self.statement()?;
        if !self.at(&TokenKind::Colon) {
            let block = self.block_rest(start, Some(pending))?;
            return Ok(block_expr(block));
        }
        let Pending::Expr(mut key) = pending else {
            return Err(self.error(
                Code::E1001,
                "a map entry is `key: value`: a `laukaz` or an assignment has no place in a map literal".to_string(),
                self.span(),
            ));
        };
        self.bump();
        let mut entries = Vec::new();
        loop {
            let value = self.expr()?;
            entries.push(MapEntry { key, value });
            if !self.eat(&TokenKind::Comma) || self.at(&TokenKind::RBrace) {
                break;
            }
            key = self.expr()?;
            self.expect(TokenKind::Colon, "`:` between a key and its value")?;
        }
        self.expect(TokenKind::RBrace, "`}` to close the map")?;
        Ok(self.mk_expr(self.since(start), ExprKind::Map(entries)))
    }

    /// `isaz c { a } ehwaz { b }`
    fn if_expr(&mut self) -> Result<Expr, Diagnostic> {
        let start = self.span();
        self.bump();
        let cond = self.expr()?;
        let then = self.block()?;
        let els = if self.at_keyword(Keyword::Else) {
            self.bump();
            if self.at_keyword(Keyword::If) {
                // `ehwaz isaz …` is one `isaz` inside another: one more level.
                self.enter()?;
                let nested = self.if_expr();
                self.leave();
                Some(Box::new(nested?))
            } else {
                let block = self.block()?;
                Some(Box::new(block_expr(block)))
            }
        } else {
            None
        };
        let span = self.since(start);
        Ok(self.mk_expr(span, ExprKind::If(Box::new(IfExpr { cond, then, els }))))
    }

    /// `mannaz e { pat => body, … }`
    fn match_expr(&mut self) -> Result<Expr, Diagnostic> {
        let start = self.span();
        self.bump();
        let scrutinee = self.expr()?;
        self.expect(TokenKind::LBrace, "`{` and the arms of the `mannaz`")?;
        let mut arms = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let pat = self.pat()?;
            self.expect(TokenKind::FatArrow, "`=>` between a pattern and the arm")?;
            let body = self.arm_body()?;
            arms.push(Arm { pat, body });
            if self.eat(&TokenKind::Comma) {
                continue;
            }
            if self.at(&TokenKind::RBrace) {
                break;
            }
            let last = arms
                .last()
                .map(|arm| arm.body.is_block_form())
                .unwrap_or(false);
            if !last {
                return Err(self.expected("`,` after the arm of the `mannaz`, or `}`"));
            }
        }
        let end = self.expect(TokenKind::RBrace, "`}` to close the `mannaz`");
        let end = end?;
        let span = start.join(end);
        Ok(self.mk_expr(
            span,
            ExprKind::Match(Box::new(MatchExpr { scrutinee, arms })),
        ))
    }

    /// The body of an arm: a block-form expression, a block, or one expression.
    fn arm_body(&mut self) -> Result<Expr, Diagnostic> {
        if self.at(&TokenKind::LBrace) {
            let block = self.block()?;
            return Ok(block_expr(block));
        }
        self.expr()
    }

    /// `raido { … }`, `raido c { … }` or `raido x ingwaz e { … }`
    fn loop_expr(&mut self) -> Result<Expr, Diagnostic> {
        let start = self.span();
        self.bump();
        let kind = if self.at(&TokenKind::LBrace) {
            LoopKind::Forever
        } else if matches!(self.peek(), TokenKind::Ident(_) | TokenKind::Underscore)
            && *self.peek_at(1) == TokenKind::Keyword(Keyword::In)
        {
            let var = self.bind_target()?;
            self.bump();
            let iter = self.expr()?;
            LoopKind::ForEach { var, iter }
        } else {
            LoopKind::While(self.expr()?)
        };
        let body = self.block()?;
        let span = self.since(start);
        Ok(self.mk_expr(span, ExprKind::Loop(Box::new(LoopExpr { kind, body }))))
    }

    /// The loop variable of `raido x ingwaz e`: a name or `_`.
    fn bind_target(&mut self) -> Result<BindTarget, Diagnostic> {
        if self.at(&TokenKind::Underscore) {
            let span = self.span();
            self.bump();
            return Ok(BindTarget::Wild(self.node(span)));
        }
        self.ident("a name for the loop variable")
            .map(BindTarget::Name)
    }

    /// `|x: T| -> U body`, `|a, b| body` or `|| body`
    fn closure(&mut self) -> Result<Expr, Diagnostic> {
        let start = self.span();
        let params = if *self.peek() == TokenKind::OrOr {
            self.bump();
            Vec::new()
        } else {
            self.expect(TokenKind::Pipe, "`|`")?;
            if self.eat(&TokenKind::Pipe) {
                Vec::new()
            } else {
                let params = self.comma_list(&TokenKind::Pipe, |p| {
                    let name = p.ident("a parameter name")?;
                    let ty = if p.eat(&TokenKind::Colon) {
                        Some(p.type_expr()?)
                    } else {
                        None
                    };
                    Ok(ClosureParam { name, ty })
                })?;
                self.expect(TokenKind::Pipe, "`|` after the parameters")?;
                params
            }
        };
        let ret = if self.eat(&TokenKind::Arrow) {
            Some(self.type_expr()?)
        } else {
            None
        };
        let body = if self.at(&TokenKind::LBrace) {
            Body::Block(self.block()?)
        } else {
            Body::Expr(Box::new(self.expr()?))
        };
        let span = self.since(start);
        Ok(self.mk_expr(
            span,
            ExprKind::Closure(Box::new(ClosureDef { params, ret, body })),
        ))
    }

    // ---- patterns --------------------------------------------------------------------

    fn pat(&mut self) -> Result<Pat, Diagnostic> {
        self.enter()?;
        let start = self.span();
        let kind = match self.peek().clone() {
            TokenKind::Underscore => {
                self.bump();
                PatKind::Wild
            }
            TokenKind::Ident(name) => {
                self.bump();
                let id = self.node(start);
                let ident = Ident { id, name };
                if self.eat(&TokenKind::LParen) {
                    let args = self.comma_list(&TokenKind::RParen, |p| p.pat())?;
                    self.expect(TokenKind::RParen, "`)`")?;
                    PatKind::Ctor { name: ident, args }
                } else {
                    PatKind::Bind(ident)
                }
            }
            TokenKind::Int(v) => {
                self.bump();
                PatKind::Lit(Lit::Int(v))
            }
            TokenKind::Float(v) => {
                self.bump();
                PatKind::Lit(Lit::Float(v))
            }
            TokenKind::Str(s) => {
                self.bump();
                PatKind::Lit(Lit::Str(s))
            }
            TokenKind::Keyword(Keyword::True) => {
                self.bump();
                PatKind::Lit(Lit::Bool(true))
            }
            TokenKind::Keyword(Keyword::False) => {
                self.bump();
                PatKind::Lit(Lit::Bool(false))
            }
            TokenKind::Minus => {
                self.bump();
                let lit = match self.peek().clone() {
                    TokenKind::Int(v) => Lit::Int(v.checked_neg().unwrap_or(v)),
                    TokenKind::Float(v) => Lit::Float(-v),
                    _ => return Err(self.expected("a number after `-` in the pattern")),
                };
                self.bump();
                PatKind::Lit(lit)
            }
            TokenKind::LParen => {
                self.bump();
                self.expect(
                    TokenKind::RParen,
                    "`)`: the only pattern in parentheses is `()`",
                )?;
                PatKind::Lit(Lit::Unit)
            }
            _ => return Err(self.expected("a pattern")),
        };
        self.leave();
        Ok(Pat {
            id: self.node(self.since(start)),
            kind,
        })
    }

    // ---- types ------------------------------------------------------------------------

    /// A type: `()`, `(a, b) -> r`, or a name with optional arguments.
    fn type_expr(&mut self) -> Result<TypeExpr, Diagnostic> {
        self.enter()?;
        let start = self.span();
        let kind = match self.peek() {
            TokenKind::LParen => {
                self.bump();
                if self.eat(&TokenKind::RParen) {
                    if self.eat(&TokenKind::Arrow) {
                        let ret = self.type_expr()?;
                        TypeExprKind::Fn {
                            params: Vec::new(),
                            ret: Box::new(ret),
                        }
                    } else {
                        TypeExprKind::Unit
                    }
                } else {
                    let params = self.comma_list(&TokenKind::RParen, |p| p.type_expr())?;
                    self.expect(TokenKind::RParen, "`)`")?;
                    if !self.eat(&TokenKind::Arrow) {
                        return Err(self.error(
                            Code::E1001,
                            "a type in parentheses must be a function type: `(Int)` alone is not one. Write `Int`, or `(Int) -> R`".to_string(),
                            self.span(),
                        ));
                    }
                    let ret = self.type_expr()?;
                    TypeExprKind::Fn {
                        params,
                        ret: Box::new(ret),
                    }
                }
            }
            TokenKind::Ident(_) => {
                let name = self.ident("a type")?;
                let args = if self.eat(&TokenKind::Lt) {
                    let args = self.comma_list(&TokenKind::Gt, |p| p.type_expr())?;
                    self.expect(TokenKind::Gt, "`>` to close the type arguments")?;
                    args
                } else {
                    Vec::new()
                };
                TypeExprKind::Name { name, args }
            }
            _ => return Err(self.expected("a type")),
        };
        self.leave();
        Ok(TypeExpr {
            id: self.node(self.since(start)),
            kind,
        })
    }
}

/// The binary operator this token is, with its binding power.
fn binary_op(kind: &TokenKind) -> Option<(BinOp, u8)> {
    let op = match kind {
        TokenKind::OrOr => BinOp::Or,
        TokenKind::AndAnd => BinOp::And,
        TokenKind::EqEq => BinOp::Eq,
        TokenKind::NotEq => BinOp::Ne,
        TokenKind::Lt => BinOp::Lt,
        TokenKind::Le => BinOp::Le,
        TokenKind::Gt => BinOp::Gt,
        TokenKind::Ge => BinOp::Ge,
        TokenKind::Plus => BinOp::Add,
        TokenKind::Minus => BinOp::Sub,
        TokenKind::Star => BinOp::Mul,
        TokenKind::Slash => BinOp::Div,
        TokenKind::Percent => BinOp::Rem,
        _ => return None,
    };
    Some((op, op.binding_power()))
}

/// A block used as an expression. It is the node of the block: one block, one node.
fn block_expr(block: Block) -> Expr {
    Expr {
        id: block.id,
        kind: ExprKind::Block(block),
    }
}

/// Is this a place a value can be stored in: a name, or a field or index of one?
fn is_place(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Ident(_) => true,
        ExprKind::Field { recv, .. } | ExprKind::Index { recv, .. } => is_place(recv),
        _ => false,
    }
}
