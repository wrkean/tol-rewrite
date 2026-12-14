//! Recursive-descent parser for Tol.

pub mod ast;

use crate::diagnostics::{Diagnostic, Span};
use crate::lexer::{Token, TokenKind};
use ast::{
    AssignOp, BinaryOp, Block, Expr, ExprKind, Function, Param, Program, Stmt, StmtKind, UnaryOp,
};

/// The result of parsing a token stream.
#[derive(Debug, Default)]
pub struct ParseOutput {
    pub program: Program,
    pub diagnostics: Vec<Diagnostic>,
}

/// Parse a token stream. Errors are recovered at statement boundaries.
pub fn parse(tokens: Vec<Token>) -> ParseOutput {
    Parser::new(tokens).parse()
}

struct Parser {
    tokens: Vec<Token>,
    current: usize,
    diagnostics: Vec<Diagnostic>,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            current: 0,
            diagnostics: Vec::new(),
        }
    }

    fn parse(mut self) -> ParseOutput {
        let mut statements = Vec::new();

        while !self.is_at_end() {
            if self.matches(&TokenKind::Dedent) {
                continue;
            }
            if let Some(stmt) = self.statement() {
                statements.push(stmt);
            } else {
                self.synchronize();
            }
        }

        ParseOutput {
            program: Program { statements },
            diagnostics: self.diagnostics,
        }
    }

    // ---- token helpers ----

    fn peek(&self) -> &TokenKind {
        &self.tokens[self.current].kind
    }

    fn peek_span(&self) -> Span {
        self.tokens[self.current].span.clone()
    }

    fn is_at_end(&self) -> bool {
        matches!(self.peek(), TokenKind::Eof)
    }

    fn advance(&mut self) {
        if !self.is_at_end() {
            self.current += 1;
        }
    }

    fn last_end(&self) -> usize {
        self.tokens[self.current.saturating_sub(1)].span.end
    }

    fn check(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(self.peek()) == std::mem::discriminant(kind)
    }

    fn matches(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn consume(&mut self, kind: &TokenKind, message: &str) -> Option<Span> {
        if self.check(kind) {
            let span = self.peek_span();
            self.advance();
            Some(span)
        } else {
            self.error_at(self.peek_span(), message);
            None
        }
    }

    fn error_at(&mut self, span: Span, message: impl Into<String>) {
        // At end of input the span is empty; point at the previous token so the
        // report has something to underline.
        let span = if span.is_empty() && self.current > 0 {
            self.tokens[self.current - 1].span.clone()
        } else {
            span
        };
        self.diagnostics
            .push(Diagnostic::error(message).with_label(span, "dito"));
    }

    fn expect_identifier(&mut self, what: &str) -> Option<(String, Span)> {
        let span = self.peek_span();
        if let TokenKind::Identifier(name) = self.peek().clone() {
            self.advance();
            Some((name, span))
        } else {
            self.error_at(span, format!("inaasahan ang pangalan ng {what}"));
            None
        }
    }

    fn synchronize(&mut self) {
        while !self.is_at_end() {
            if matches!(self.peek(), TokenKind::SemiColon) {
                self.advance();
                return;
            }
            if matches!(
                self.peek(),
                TokenKind::Ang
                    | TokenKind::Paraan
                    | TokenKind::Klase
                    | TokenKind::Kunin
                    | TokenKind::Kung
                    | TokenKind::Habang
                    | TokenKind::Bawat
                    | TokenKind::Ibalik
                    | TokenKind::Biyakin
                    | TokenKind::Ituloy
                    | TokenKind::Dedent
            ) {
                return;
            }
            self.advance();
        }
    }

    // ---- statements ----

    fn statement(&mut self) -> Option<Stmt> {
        match self.peek() {
            TokenKind::Ang => self.let_statement(),
            TokenKind::Paraan => self.function_statement(),
            TokenKind::Klase => self.class_statement(),
            TokenKind::Kung => self.if_statement(),
            TokenKind::Habang => self.while_statement(),
            TokenKind::Bawat => self.foreach_statement(),
            TokenKind::Kunin => self.import_statement(),
            TokenKind::Ibalik => self.return_statement(),
            TokenKind::Biyakin => self.simple_statement(StmtKind::Break),
            TokenKind::Ituloy => self.simple_statement(StmtKind::Continue),
            _ => self.expression_statement(),
        }
    }

    fn let_statement(&mut self) -> Option<Stmt> {
        let start = self.peek_span().start;
        self.advance(); // ang
        let (name, name_span) = self.expect_identifier("variable")?;
        self.consume(&TokenKind::Equal, "inaasahan ang `=`")?;
        let value = self.expression()?;
        self.consume(&TokenKind::SemiColon, "inaasahan ang bagong linya o `;`")?;
        Some(Stmt {
            kind: StmtKind::Let {
                name,
                name_span,
                value,
            },
            span: start..self.last_end(),
        })
    }

    fn function_statement(&mut self) -> Option<Stmt> {
        let function = self.function()?;
        Some(Stmt {
            span: function.span.clone(),
            kind: StmtKind::Function(function),
        })
    }

    fn function(&mut self) -> Option<Function> {
        let start = self.peek_span().start;
        self.advance(); // paraan
        let (name, name_span) = self.expect_identifier("paraan")?;
        self.consume(&TokenKind::LParen, "inaasahan ang `(`")?;
        let params = self.params()?;
        self.consume(&TokenKind::RParen, "inaasahan ang `)`")?;
        self.consume(&TokenKind::Colon, "inaasahan ang `:`")?;
        let body = self.block()?;
        Some(Function {
            name,
            name_span,
            params,
            body,
            span: start..self.last_end(),
        })
    }

    fn params(&mut self) -> Option<Vec<Param>> {
        let mut params = Vec::new();
        if self.check(&TokenKind::RParen) {
            return Some(params);
        }
        loop {
            let (name, span) = self.expect_identifier("parametro")?;
            params.push(Param { name, span });
            if !self.matches(&TokenKind::Comma) {
                break;
            }
            if self.check(&TokenKind::RParen) {
                break;
            }
        }
        Some(params)
    }

    fn class_statement(&mut self) -> Option<Stmt> {
        let start = self.peek_span().start;
        self.advance(); // klase
        let (name, name_span) = self.expect_identifier("klase")?;
        let mut methods = Vec::new();

        if self.matches(&TokenKind::Colon) {
            let block = self.block()?;
            for stmt in block.statements {
                match stmt.kind {
                    StmtKind::Function(function) => methods.push(function),
                    _ => self.error_at(
                        stmt.span,
                        "tanging `paraan` ang pinapayagan sa loob ng `klase`",
                    ),
                }
            }
        } else {
            self.consume(
                &TokenKind::SemiColon,
                "inaasahan ang `:` at bloke, o bagong linya",
            )?;
        }

        Some(Stmt {
            kind: StmtKind::Class {
                name,
                name_span,
                methods,
            },
            span: start..self.last_end(),
        })
    }

    fn if_statement(&mut self) -> Option<Stmt> {
        let start = self.peek_span().start;
        self.advance(); // kung
        let condition = self.expression()?;
        self.consume(&TokenKind::Colon, "inaasahan ang `:`")?;
        let then_branch = self.block()?;

        let mut elifs = Vec::new();
        while self.matches(&TokenKind::Kundi) {
            let condition = self.expression()?;
            self.consume(&TokenKind::Colon, "inaasahan ang `:`")?;
            let block = self.block()?;
            elifs.push((condition, block));
        }

        let else_branch = if self.matches(&TokenKind::Kungwala) {
            self.consume(&TokenKind::Colon, "inaasahan ang `:`")?;
            Some(self.block()?)
        } else {
            None
        };

        Some(Stmt {
            kind: StmtKind::If {
                condition,
                then_branch,
                elifs,
                else_branch,
            },
            span: start..self.last_end(),
        })
    }

    fn while_statement(&mut self) -> Option<Stmt> {
        let start = self.peek_span().start;
        self.advance(); // habang
        let condition = self.expression()?;
        self.consume(&TokenKind::Colon, "inaasahan ang `:`")?;
        let body = self.block()?;
        Some(Stmt {
            kind: StmtKind::While { condition, body },
            span: start..self.last_end(),
        })
    }

    fn foreach_statement(&mut self) -> Option<Stmt> {
        let start = self.peek_span().start;
        self.advance(); // bawat
        let (binding, binding_span) = self.expect_identifier("variable")?;
        self.consume(&TokenKind::Sa, "inaasahan ang `sa`")?;
        let iterable = self.expression()?;
        self.consume(&TokenKind::Colon, "inaasahan ang `:`")?;
        let body = self.block()?;
        Some(Stmt {
            kind: StmtKind::ForEach {
                binding,
                binding_span,
                iterable,
                body,
            },
            span: start..self.last_end(),
        })
    }

    fn import_statement(&mut self) -> Option<Stmt> {
        let start = self.peek_span().start;
        self.advance(); // kunin
        let mut segments = Vec::new();

        loop {
            if self.matches(&TokenKind::DotDot) {
                segments.push("..".to_string());
            } else if let Some((name, _)) = self.expect_identifier("module") {
                segments.push(name);
            } else {
                return None;
            }

            if !self.matches(&TokenKind::Slash) {
                break;
            }
        }

        self.consume(&TokenKind::SemiColon, "inaasahan ang bagong linya o `;`")?;
        Some(Stmt {
            kind: StmtKind::Import { segments },
            span: start..self.last_end(),
        })
    }

    fn return_statement(&mut self) -> Option<Stmt> {
        let start = self.peek_span().start;
        self.advance(); // ibalik
        let value = if self.check(&TokenKind::SemiColon) {
            None
        } else {
            Some(self.expression()?)
        };
        self.consume(&TokenKind::SemiColon, "inaasahan ang bagong linya o `;`")?;
        Some(Stmt {
            kind: StmtKind::Return { value },
            span: start..self.last_end(),
        })
    }

    fn simple_statement(&mut self, kind: StmtKind) -> Option<Stmt> {
        let start = self.peek_span().start;
        self.advance();
        self.consume(&TokenKind::SemiColon, "inaasahan ang bagong linya o `;`")?;
        Some(Stmt {
            kind,
            span: start..self.last_end(),
        })
    }

    fn expression_statement(&mut self) -> Option<Stmt> {
        let start = self.peek_span().start;
        let expr = self.expression()?;
        self.consume(&TokenKind::SemiColon, "inaasahan ang bagong linya o `;`")?;
        Some(Stmt {
            kind: StmtKind::Expr(expr),
            span: start..self.last_end(),
        })
    }

    fn block(&mut self) -> Option<Block> {
        let start = self.peek_span().start;
        self.consume(&TokenKind::Indent, "inaasahan ang naka-indent na bloke")?;

        let mut statements = Vec::new();
        while !self.check(&TokenKind::Dedent) && !self.is_at_end() {
            if let Some(stmt) = self.statement() {
                statements.push(stmt);
            } else {
                self.synchronize();
            }
        }

        self.consume(&TokenKind::Dedent, "inaasahan ang dulo ng bloke")?;
        Some(Block {
            statements,
            span: start..self.last_end(),
        })
    }

    // ---- expressions ----

    fn expression(&mut self) -> Option<Expr> {
        self.assignment()
    }

    fn assignment(&mut self) -> Option<Expr> {
        let expr = self.or()?;
        let op = match self.peek() {
            TokenKind::Equal => AssignOp::Assign,
            TokenKind::PlusEq => AssignOp::Add,
            TokenKind::MinusEq => AssignOp::Sub,
            TokenKind::StarEq => AssignOp::Mul,
            TokenKind::SlashEq => AssignOp::Div,
            TokenKind::PercentEq => AssignOp::Mod,
            _ => return Some(expr),
        };
        self.advance();
        let value = self.assignment()?;
        let span = expr.span.start..value.span.end;
        Some(Expr {
            kind: ExprKind::Assign {
                target: Box::new(expr),
                op,
                value: Box::new(value),
            },
            span,
        })
    }

    fn or(&mut self) -> Option<Expr> {
        self.binary(Self::and, &[(TokenKind::O, BinaryOp::Or)])
    }

    fn and(&mut self) -> Option<Expr> {
        self.binary(Self::equality, &[(TokenKind::At, BinaryOp::And)])
    }

    fn equality(&mut self) -> Option<Expr> {
        self.binary(
            Self::comparison,
            &[
                (TokenKind::EqualEq, BinaryOp::Eq),
                (TokenKind::NotEq, BinaryOp::Ne),
            ],
        )
    }

    fn comparison(&mut self) -> Option<Expr> {
        self.binary(
            Self::range,
            &[
                (TokenKind::Greater, BinaryOp::Gt),
                (TokenKind::GreatEq, BinaryOp::Ge),
                (TokenKind::Less, BinaryOp::Lt),
                (TokenKind::LessEq, BinaryOp::Le),
            ],
        )
    }

    fn range(&mut self) -> Option<Expr> {
        let expr = self.term()?;
        let inclusive = match self.peek() {
            TokenKind::DotDot => false,
            TokenKind::DotDotEq => true,
            _ => return Some(expr),
        };
        self.advance();
        let end = self.term()?;
        let span = expr.span.start..end.span.end;
        Some(Expr {
            kind: ExprKind::Range {
                start: Box::new(expr),
                end: Box::new(end),
                inclusive,
            },
            span,
        })
    }

    fn term(&mut self) -> Option<Expr> {
        self.binary(
            Self::factor,
            &[
                (TokenKind::Plus, BinaryOp::Add),
                (TokenKind::Minus, BinaryOp::Sub),
            ],
        )
    }

    fn factor(&mut self) -> Option<Expr> {
        self.binary(
            Self::unary,
            &[
                (TokenKind::Star, BinaryOp::Mul),
                (TokenKind::Slash, BinaryOp::Div),
                (TokenKind::Percent, BinaryOp::Mod),
            ],
        )
    }

    fn binary(
        &mut self,
        next: fn(&mut Self) -> Option<Expr>,
        ops: &[(TokenKind, BinaryOp)],
    ) -> Option<Expr> {
        let mut expr = next(self)?;
        loop {
            let op = ops
                .iter()
                .find(|(kind, _)| self.check(kind))
                .map(|(_, op)| *op);
            let Some(op) = op else { break };
            self.advance();
            let right = next(self)?;
            let span = expr.span.start..right.span.end;
            expr = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(expr),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(expr)
    }

    fn unary(&mut self) -> Option<Expr> {
        let start = self.peek_span().start;
        let op = match self.peek() {
            TokenKind::Di => Some(UnaryOp::Not),
            TokenKind::Minus => Some(UnaryOp::Neg),
            _ => None,
        };

        if let Some(op) = op {
            self.advance();
            let operand = self.unary()?;
            let span = start..operand.span.end;
            return Some(Expr {
                kind: ExprKind::Unary {
                    op,
                    operand: Box::new(operand),
                },
                span,
            });
        }

        self.postfix()
    }

    fn postfix(&mut self) -> Option<Expr> {
        let mut expr = self.primary()?;
        loop {
            match self.peek() {
                TokenKind::LParen => {
                    self.advance();
                    let args = self.arguments()?;
                    self.consume(&TokenKind::RParen, "inaasahan ang `)`")?;
                    let span = expr.span.start..self.last_end();
                    expr = Expr {
                        kind: ExprKind::Call {
                            callee: Box::new(expr),
                            args,
                        },
                        span,
                    };
                }
                TokenKind::Dot => {
                    self.advance();
                    let (name, _) = self.expect_identifier("paraang")?;
                    let span = expr.span.start..self.last_end();
                    expr = Expr {
                        kind: ExprKind::Field {
                            object: Box::new(expr),
                            name,
                        },
                        span,
                    };
                }
                TokenKind::LSquare => {
                    self.advance();
                    let index = self.expression()?;
                    self.consume(&TokenKind::RSquare, "inaasahan ang `]`")?;
                    let span = expr.span.start..self.last_end();
                    expr = Expr {
                        kind: ExprKind::Index {
                            object: Box::new(expr),
                            index: Box::new(index),
                        },
                        span,
                    };
                }
                _ => break,
            }
        }
        Some(expr)
    }

    fn arguments(&mut self) -> Option<Vec<Expr>> {
        let mut args = Vec::new();
        if self.check(&TokenKind::RParen) {
            return Some(args);
        }
        loop {
            args.push(self.expression()?);
            if !self.matches(&TokenKind::Comma) {
                break;
            }
            if self.check(&TokenKind::RParen) {
                break;
            }
        }
        Some(args)
    }

    fn primary(&mut self) -> Option<Expr> {
        let span = self.peek_span();

        match self.peek().clone() {
            TokenKind::Int(value) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Int(value),
                    span,
                })
            }
            TokenKind::Float(value) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Float(value),
                    span,
                })
            }
            TokenKind::Str(value) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Str(value),
                    span,
                })
            }
            TokenKind::Totoo => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Bool(true),
                    span,
                })
            }
            TokenKind::Mali => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Bool(false),
                    span,
                })
            }
            TokenKind::Identifier(name) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Identifier(name),
                    span,
                })
            }
            TokenKind::Sarili => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::SelfValue,
                    span,
                })
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.expression()?;
                self.consume(&TokenKind::RParen, "inaasahan ang `)`")?;
                Some(expr)
            }
            TokenKind::Pipe => self.lambda(),
            TokenKind::LSquare => self.list_literal(),
            TokenKind::AtSign => self.list_init(),
            _ => {
                self.error_at(span, "inaasahan ang isang expression");
                None
            }
        }
    }

    fn lambda(&mut self) -> Option<Expr> {
        let start = self.peek_span().start;
        self.advance(); // |
        let mut params = Vec::new();

        if !self.check(&TokenKind::Pipe) {
            loop {
                let (name, span) = self.expect_identifier("parametro")?;
                params.push(Param { name, span });
                if !self.matches(&TokenKind::Comma) {
                    break;
                }
                if self.check(&TokenKind::Pipe) {
                    break;
                }
            }
        }

        self.consume(&TokenKind::Pipe, "inaasahan ang `|`")?;
        let body = self.expression()?;
        let span = start..body.span.end;
        Some(Expr {
            kind: ExprKind::Lambda {
                params,
                body: Box::new(body),
            },
            span,
        })
    }

    fn list_literal(&mut self) -> Option<Expr> {
        let start = self.peek_span().start;
        self.advance(); // [
        let mut elements = Vec::new();

        if !self.check(&TokenKind::RSquare) {
            loop {
                elements.push(self.expression()?);
                if !self.matches(&TokenKind::Comma) {
                    break;
                }
                if self.check(&TokenKind::RSquare) {
                    break;
                }
            }
        }

        self.consume(&TokenKind::RSquare, "inaasahan ang `]`")?;
        Some(Expr {
            kind: ExprKind::List(elements),
            span: start..self.last_end(),
        })
    }

    fn list_init(&mut self) -> Option<Expr> {
        let start = self.peek_span().start;
        self.advance(); // @
        self.consume(&TokenKind::LSquare, "inaasahan ang `[`")?;
        let value = self.expression()?;
        self.consume(&TokenKind::SemiColon, "inaasahan ang `;`")?;
        let size = self.expression()?;
        self.consume(&TokenKind::RSquare, "inaasahan ang `]`")?;
        Some(Expr {
            kind: ExprKind::ListInit {
                value: Box::new(value),
                size: Box::new(size),
            },
            span: start..self.last_end(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_source(source: &str) -> ParseOutput {
        let lexed = crate::lexer::lex(source);
        assert!(lexed.diagnostics.is_empty(), "{:?}", lexed.diagnostics);
        parse(lexed.tokens)
    }

    fn parse_ok(source: &str) -> Program {
        let output = parse_source(source);
        assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
        output.program
    }

    #[test]
    fn parses_let_statement() {
        let program = parse_ok("ang x = 1");
        assert_eq!(program.statements.len(), 1);
        assert!(matches!(program.statements[0].kind, StmtKind::Let { .. }));
    }

    #[test]
    fn parses_function_with_params() {
        let program = parse_ok("paraan idagdag(a, b,):\n    ibalik a + b");
        let StmtKind::Function(function) = &program.statements[0].kind else {
            panic!("expected function");
        };
        assert_eq!(function.name, "idagdag");
        assert_eq!(function.params.len(), 2);
        assert_eq!(function.body.statements.len(), 1);
    }

    #[test]
    fn parses_if_elif_else() {
        let program = parse_ok(
            "kung x > 0:\n    ang y = 1\nkundi x < 0:\n    ang y = 2\nkungwala:\n    ang y = 3",
        );
        let StmtKind::If {
            elifs, else_branch, ..
        } = &program.statements[0].kind
        else {
            panic!("expected if");
        };
        assert_eq!(elifs.len(), 1);
        assert!(else_branch.is_some());
    }

    #[test]
    fn parses_loops() {
        let program = parse_ok("habang totoo:\n    biyakin\nbawat x sa 0..=10:\n    ituloy");
        assert!(matches!(program.statements[0].kind, StmtKind::While { .. }));
        assert!(matches!(
            program.statements[1].kind,
            StmtKind::ForEach { .. }
        ));
    }

    #[test]
    fn parses_class_with_methods() {
        let program = parse_ok(
            "klase Tao:\n    paraan bago(pangalan):\n        sarili.pangalan = pangalan\n\n    paraan bati():\n        ibalik sarili.pangalan",
        );
        let StmtKind::Class { methods, .. } = &program.statements[0].kind else {
            panic!("expected class");
        };
        assert_eq!(methods.len(), 2);
    }

    #[test]
    fn parses_empty_class() {
        let program = parse_ok("klase WalangLaman");
        let StmtKind::Class { methods, .. } = &program.statements[0].kind else {
            panic!("expected class");
        };
        assert!(methods.is_empty());
    }

    #[test]
    fn parses_import_paths() {
        let program = parse_ok("kunin my_lib\nkunin lib/utils\nkunin ../shared");
        let paths: Vec<Vec<String>> = program
            .statements
            .iter()
            .map(|stmt| match &stmt.kind {
                StmtKind::Import { segments } => segments.clone(),
                _ => panic!("expected import"),
            })
            .collect();
        assert_eq!(paths[0], vec!["my_lib"]);
        assert_eq!(paths[1], vec!["lib", "utils"]);
        assert_eq!(paths[2], vec!["..", "shared"]);
    }

    #[test]
    fn range_binds_looser_than_arithmetic() {
        let program = parse_ok("ang x = 0..=n - 1");
        let StmtKind::Let { value, .. } = &program.statements[0].kind else {
            panic!("expected let");
        };
        let ExprKind::Range { end, inclusive, .. } = &value.kind else {
            panic!("expected range");
        };
        assert!(*inclusive);
        assert!(matches!(
            end.kind,
            ExprKind::Binary {
                op: BinaryOp::Sub,
                ..
            }
        ));
    }

    #[test]
    fn assignment_is_right_associative() {
        let program = parse_ok("a = b = 1");
        let StmtKind::Expr(expr) = &program.statements[0].kind else {
            panic!("expected expr");
        };
        let ExprKind::Assign { value, .. } = &expr.kind else {
            panic!("expected assign");
        };
        assert!(matches!(value.kind, ExprKind::Assign { .. }));
    }

    #[test]
    fn parses_postfix_chain() {
        let program = parse_ok("ang x = (0..=6).hakbang(2).iter()");
        let StmtKind::Let { value, .. } = &program.statements[0].kind else {
            panic!("expected let");
        };
        assert!(matches!(value.kind, ExprKind::Call { .. }));
    }

    #[test]
    fn parses_lambdas_and_lists() {
        let program = parse_ok("ang f = |x| x * 2\nang xs = [1, 2, 3,]");
        assert_eq!(program.statements.len(), 2);
    }

    #[test]
    fn parses_list_init() {
        let program = parse_ok("ang xs = @[0; 10]");
        let StmtKind::Let { value, .. } = &program.statements[0].kind else {
            panic!("expected let");
        };
        assert!(matches!(value.kind, ExprKind::ListInit { .. }));
    }

    #[test]
    fn recovers_from_bad_statement() {
        let output = parse_source("ang = 1\nang y = 2");
        assert!(!output.diagnostics.is_empty());
        assert!(output.program.statements.iter().any(|stmt| matches!(
            &stmt.kind,
            StmtKind::Let { name, .. } if name == "y"
        )));
    }

    #[test]
    fn rejects_non_method_in_class() {
        let output = parse_source("klase Tao:\n    ang x = 1");
        assert!(
            output
                .diagnostics
                .iter()
                .any(|d| d.message.contains("tanging `paraan`"))
        );
    }
}
