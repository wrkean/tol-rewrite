//! Lexical analysis: turns source text into tokens.
//!
//! Tol is indentation-based, so the lexer also emits [`TokenKind::Indent`] and
//! [`TokenKind::Dedent`] tokens, and infers semicolons at the end of lines that
//! complete a statement.

pub mod token;

use crate::diagnostics::{Diagnostic, Span};
pub use token::{Token, TokenKind};

/// The result of lexing a source file.
#[derive(Debug, Default)]
pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Lex a source file.
pub fn lex(source: &str) -> LexOutput {
    Lexer::new(source).lex()
}

struct Lexer<'a> {
    source: &'a str,
    current: usize,
    line_start: bool,
    bracket_depth: usize,
    indents: Vec<String>,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            current: 0,
            line_start: true,
            bracket_depth: 0,
            indents: vec![String::new()],
            tokens: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn lex(mut self) -> LexOutput {
        loop {
            if self.line_start && self.bracket_depth == 0 {
                let has_content = self.handle_line_start();
                self.line_start = false;
                if !has_content {
                    continue;
                }
            }

            let Some(c) = self.peek() else {
                break;
            };

            match c {
                ' ' | '\t' | '\r' => {
                    self.advance();
                }
                '\n' => self.newline(),
                '#' => {
                    while !matches!(self.peek(), None | Some('\n')) {
                        self.advance();
                    }
                }
                '(' => {
                    self.bracket_depth += 1;
                    self.single(TokenKind::LParen);
                }
                ')' => {
                    self.bracket_depth = self.bracket_depth.saturating_sub(1);
                    self.single(TokenKind::RParen);
                }
                '[' => {
                    self.bracket_depth += 1;
                    self.single(TokenKind::LSquare);
                }
                ']' => {
                    self.bracket_depth = self.bracket_depth.saturating_sub(1);
                    self.single(TokenKind::RSquare);
                }
                ',' => self.single(TokenKind::Comma),
                ':' => self.single(TokenKind::Colon),
                ';' => self.single(TokenKind::SemiColon),
                '|' => self.single(TokenKind::Pipe),
                '@' => self.single(TokenKind::AtSign),
                '.' => {
                    let start = self.current;
                    self.advance();
                    if self.peek() == Some('.') {
                        self.advance();
                        if self.peek() == Some('=') {
                            self.advance();
                            self.push(TokenKind::DotDotEq, start..self.current);
                        } else {
                            self.push(TokenKind::DotDot, start..self.current);
                        }
                    } else {
                        self.push(TokenKind::Dot, start..self.current);
                    }
                }
                '+' => {
                    let start = self.current;
                    self.advance();
                    if self.matches('=') {
                        self.push(TokenKind::PlusEq, start..self.current);
                    } else {
                        self.push(TokenKind::Plus, start..self.current);
                    }
                }
                '-' => {
                    let start = self.current;
                    self.advance();
                    if self.matches('=') {
                        self.push(TokenKind::MinusEq, start..self.current);
                    } else {
                        self.push(TokenKind::Minus, start..self.current);
                    }
                }
                '*' => {
                    let start = self.current;
                    self.advance();
                    if self.matches('=') {
                        self.push(TokenKind::StarEq, start..self.current);
                    } else {
                        self.push(TokenKind::Star, start..self.current);
                    }
                }
                '/' => {
                    let start = self.current;
                    self.advance();
                    if self.matches('=') {
                        self.push(TokenKind::SlashEq, start..self.current);
                    } else {
                        self.push(TokenKind::Slash, start..self.current);
                    }
                }
                '%' => {
                    let start = self.current;
                    self.advance();
                    if self.matches('=') {
                        self.push(TokenKind::PercentEq, start..self.current);
                    } else {
                        self.push(TokenKind::Percent, start..self.current);
                    }
                }
                '=' => {
                    let start = self.current;
                    self.advance();
                    if self.matches('=') {
                        self.push(TokenKind::EqualEq, start..self.current);
                    } else {
                        self.push(TokenKind::Equal, start..self.current);
                    }
                }
                '!' => {
                    let start = self.current;
                    self.advance();
                    if self.matches('=') {
                        self.push(TokenKind::NotEq, start..self.current);
                    } else {
                        self.unexpected('!', start..self.current);
                    }
                }
                '>' => {
                    let start = self.current;
                    self.advance();
                    if self.matches('=') {
                        self.push(TokenKind::GreatEq, start..self.current);
                    } else {
                        self.push(TokenKind::Greater, start..self.current);
                    }
                }
                '<' => {
                    let start = self.current;
                    self.advance();
                    if self.matches('=') {
                        self.push(TokenKind::LessEq, start..self.current);
                    } else {
                        self.push(TokenKind::Less, start..self.current);
                    }
                }
                '"' => self.string(),
                c if c.is_ascii_digit() => self.number(),
                c if is_identifier_start(c) => self.identifier(),
                other => {
                    let start = self.current;
                    self.advance();
                    self.unexpected(other, start..self.current);
                }
            }
        }

        if self
            .tokens
            .last()
            .is_some_and(|t| t.kind.infers_semicolon())
        {
            let at = self.current..self.current;
            self.push(TokenKind::SemiColon, at);
        }
        while self.indents.len() > 1 {
            self.indents.pop();
            let at = self.current..self.current;
            self.push(TokenKind::Dedent, at);
        }
        let end = self.current..self.current;
        self.push(TokenKind::Eof, end);

        LexOutput {
            tokens: self.tokens,
            diagnostics: self.diagnostics,
        }
    }

    fn peek(&self) -> Option<char> {
        self.source[self.current..].chars().next()
    }

    fn peek_next(&self) -> Option<char> {
        let mut chars = self.source[self.current..].chars();
        chars.next();
        chars.next()
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.current += c.len_utf8();
        Some(c)
    }

    fn matches(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn push(&mut self, kind: TokenKind, span: Span) {
        self.tokens.push(Token::new(kind, span));
    }

    fn single(&mut self, kind: TokenKind) {
        let start = self.current;
        self.advance();
        self.push(kind, start..self.current);
    }

    fn unexpected(&mut self, c: char, span: Span) {
        self.diagnostics.push(
            Diagnostic::error(format!("hindi inaasahang karakter na `{c}`"))
                .with_label(span, "hindi ito mabasa"),
        );
    }

    fn newline(&mut self) {
        let start = self.current;
        self.advance();
        if self.bracket_depth == 0 {
            if self
                .tokens
                .last()
                .is_some_and(|t| t.kind.infers_semicolon())
            {
                self.push(TokenKind::SemiColon, start..self.current);
            }
            self.line_start = true;
        }
    }

    /// Handle the indentation at the start of a line.
    ///
    /// Returns `true` if the line has content (so the main loop can lex it),
    /// `false` for blank and comment-only lines.
    fn handle_line_start(&mut self) -> bool {
        let start = self.current;
        while matches!(self.peek(), Some(' ') | Some('\t')) {
            self.advance();
        }

        match self.peek() {
            None | Some('\n') | Some('#') => return false,
            _ => {}
        }

        let indent = &self.source[start..self.current];
        let current = self.indents.last().map(String::as_str).unwrap_or("");

        if indent == current {
            return true;
        }

        if indent.starts_with(current) {
            self.indents.push(indent.to_string());
            self.push(TokenKind::Indent, start..self.current);
            return true;
        }

        // Dedent: pop until we land exactly on an outer level.
        while let Some(top) = self.indents.last() {
            if top == indent {
                break;
            }
            if indent.starts_with(top) {
                // We are between two levels: not a valid dedent target.
                self.diagnostics.push(
                    Diagnostic::error("hindi tugma ang indentation")
                        .with_label(start..self.current, "hindi ito katugma ng anumang bloke")
                        .with_help("panatilihing pareho ang indentation sa loob ng isang bloke"),
                );
                break;
            }
            self.indents.pop();
            self.push(TokenKind::Dedent, start..self.current);
        }

        true
    }

    fn string(&mut self) {
        let start = self.current;
        self.advance(); // opening quote
        let mut value = String::new();

        loop {
            match self.peek() {
                Some('"') => {
                    self.advance();
                    self.push(TokenKind::Str(value), start..self.current);
                    return;
                }
                Some('\\') => {
                    self.advance();
                    match self.advance() {
                        Some('n') => value.push('\n'),
                        Some('t') => value.push('\t'),
                        Some('"') => value.push('"'),
                        Some('\\') => value.push('\\'),
                        Some(other) => value.push(other),
                        None => break,
                    }
                }
                Some('\n') | None => break,
                Some(c) => {
                    self.advance();
                    value.push(c);
                }
            }
        }

        self.diagnostics.push(
            Diagnostic::error("hindi sarado ang string")
                .with_label(start..self.current, "dito nagsimula ang string")
                .with_help("magdagdag ng `\"` sa dulo"),
        );
    }

    fn number(&mut self) {
        let start = self.current;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.advance();
        }

        let mut is_float = false;
        if self.peek() == Some('.') && self.peek_next().is_some_and(|c| c.is_ascii_digit()) {
            is_float = true;
            self.advance();
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.advance();
            }
        }

        let text = &self.source[start..self.current];
        let kind = if is_float {
            TokenKind::Float(text.parse().expect("valid float literal"))
        } else {
            TokenKind::Int(text.parse().expect("valid integer literal"))
        };
        self.push(kind, start..self.current);
    }

    fn identifier(&mut self) {
        let start = self.current;
        while self.peek().is_some_and(is_identifier_continue) {
            self.advance();
        }
        let text = &self.source[start..self.current];
        let kind =
            TokenKind::keyword(text).unwrap_or_else(|| TokenKind::Identifier(text.to_string()));
        self.push(kind, start..self.current);
    }
}

fn is_identifier_start(c: char) -> bool {
    c == '_' || c.is_ascii_alphabetic()
}

fn is_identifier_continue(c: char) -> bool {
    c == '_' || c.is_ascii_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<TokenKind> {
        let output = lex(source);
        assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
        output.tokens.into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn lexes_keywords_identifiers_and_literals() {
        assert_eq!(
            kinds("ang x = 1"),
            vec![
                TokenKind::Ang,
                TokenKind::Identifier("x".into()),
                TokenKind::Equal,
                TokenKind::Int(1),
                TokenKind::SemiColon,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn lexes_all_keywords() {
        let source = "ang paraan kung kundi kungwala habang bawat sa biyakin ituloy ibalik klase kunin sarili totoo mali at o di";
        let expected = vec![
            TokenKind::Ang,
            TokenKind::Paraan,
            TokenKind::Kung,
            TokenKind::Kundi,
            TokenKind::Kungwala,
            TokenKind::Habang,
            TokenKind::Bawat,
            TokenKind::Sa,
            TokenKind::Biyakin,
            TokenKind::Ituloy,
            TokenKind::Ibalik,
            TokenKind::Klase,
            TokenKind::Kunin,
            TokenKind::Sarili,
            TokenKind::Totoo,
            TokenKind::Mali,
            TokenKind::At,
            TokenKind::O,
            TokenKind::Di,
            TokenKind::Eof,
        ];
        assert_eq!(kinds(source), expected);
    }

    #[test]
    fn infers_semicolons_at_line_end() {
        assert_eq!(
            kinds("ang x = 1\nang y = 2"),
            vec![
                TokenKind::Ang,
                TokenKind::Identifier("x".into()),
                TokenKind::Equal,
                TokenKind::Int(1),
                TokenKind::SemiColon,
                TokenKind::Ang,
                TokenKind::Identifier("y".into()),
                TokenKind::Equal,
                TokenKind::Int(2),
                TokenKind::SemiColon,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn does_not_infer_semicolons_after_colon_or_operator() {
        assert_eq!(
            kinds("kung totoo:\n    1 + \n    2"),
            vec![
                TokenKind::Kung,
                TokenKind::Totoo,
                TokenKind::Colon,
                TokenKind::Indent,
                TokenKind::Int(1),
                TokenKind::Plus,
                TokenKind::Int(2),
                TokenKind::SemiColon,
                TokenKind::Dedent,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn does_not_infer_semicolons_inside_brackets() {
        assert_eq!(
            kinds("f(\n  1,\n  2\n)"),
            vec![
                TokenKind::Identifier("f".into()),
                TokenKind::LParen,
                TokenKind::Int(1),
                TokenKind::Comma,
                TokenKind::Int(2),
                TokenKind::RParen,
                TokenKind::SemiColon,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn emits_indent_and_dedent() {
        assert_eq!(
            kinds("kung totoo:\n    ang x = 1\nang y = 2"),
            vec![
                TokenKind::Kung,
                TokenKind::Totoo,
                TokenKind::Colon,
                TokenKind::Indent,
                TokenKind::Ang,
                TokenKind::Identifier("x".into()),
                TokenKind::Equal,
                TokenKind::Int(1),
                TokenKind::SemiColon,
                TokenKind::Dedent,
                TokenKind::Ang,
                TokenKind::Identifier("y".into()),
                TokenKind::Equal,
                TokenKind::Int(2),
                TokenKind::SemiColon,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn ignores_blank_and_comment_lines() {
        assert_eq!(
            kinds("kung totoo:\n    # komento\n\n    ang x = 1"),
            vec![
                TokenKind::Kung,
                TokenKind::Totoo,
                TokenKind::Colon,
                TokenKind::Indent,
                TokenKind::Ang,
                TokenKind::Identifier("x".into()),
                TokenKind::Equal,
                TokenKind::Int(1),
                TokenKind::SemiColon,
                TokenKind::Dedent,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn distinguishes_floats_from_ranges() {
        assert_eq!(
            kinds("0..6 1.5"),
            vec![
                TokenKind::Int(0),
                TokenKind::DotDot,
                TokenKind::Int(6),
                TokenKind::Float(1.5),
                TokenKind::SemiColon,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn lexes_strings_with_escapes() {
        assert_eq!(
            kinds(r#""a\nb\t\"c\\""#),
            vec![
                TokenKind::Str("a\nb\t\"c\\".into()),
                TokenKind::SemiColon,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn reports_unterminated_string() {
        let output = lex("\"hindi sarado");
        assert_eq!(output.diagnostics.len(), 1);
        assert!(output.diagnostics[0].message.contains("hindi sarado"));
    }

    #[test]
    fn reports_mismatched_dedent() {
        let output = lex("kung totoo:\n        ang x = 1\n    ang y = 2");
        assert_eq!(output.diagnostics.len(), 1);
        assert!(output.diagnostics[0].message.contains("indentation"));
    }

    #[test]
    fn reports_unexpected_character() {
        let output = lex("ang x = $");
        assert_eq!(output.diagnostics.len(), 1);
        assert!(output.diagnostics[0].message.contains('$'));
    }

    #[test]
    fn handles_crlf() {
        assert_eq!(
            kinds("ang x = 1\r\nang y = 2"),
            vec![
                TokenKind::Ang,
                TokenKind::Identifier("x".into()),
                TokenKind::Equal,
                TokenKind::Int(1),
                TokenKind::SemiColon,
                TokenKind::Ang,
                TokenKind::Identifier("y".into()),
                TokenKind::Equal,
                TokenKind::Int(2),
                TokenKind::SemiColon,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn keeps_unicode_inside_strings() {
        assert_eq!(
            kinds("\"Kumusta, mundo!\""),
            vec![
                TokenKind::Str("Kumusta, mundo!".into()),
                TokenKind::SemiColon,
                TokenKind::Eof,
            ]
        );
    }
}
