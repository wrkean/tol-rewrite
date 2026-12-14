//! Tokens produced by the lexer.

use crate::diagnostics::Span;

/// A lexical token with its source span.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// Every kind of token Tol knows about.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Keywords
    Ang,
    Paraan,
    Kung,
    Kundi,
    Kungwala,
    Habang,
    Bawat,
    Sa,
    Biyakin,
    Ituloy,
    Ibalik,
    Klase,
    Kunin,
    Sarili,
    Totoo,
    Mali,
    At,
    O,
    Di,

    // Literals and names
    Int(i64),
    Float(f64),
    Str(String),
    Identifier(String),

    // Punctuation
    LParen,
    RParen,
    LSquare,
    RSquare,
    Comma,
    Colon,
    Dot,
    DotDot,
    DotDotEq,
    SemiColon,
    Pipe,
    AtSign,

    // Operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    Equal,
    EqualEq,
    NotEq,
    Greater,
    GreatEq,
    Less,
    LessEq,

    // Layout
    Indent,
    Dedent,
    Eof,
}

impl TokenKind {
    /// Whether a line ending in this token should be treated as the end of a
    /// statement, and therefore get an inferred semicolon.
    pub fn infers_semicolon(&self) -> bool {
        matches!(
            self,
            TokenKind::RParen
                | TokenKind::RSquare
                | TokenKind::Identifier(_)
                | TokenKind::Int(_)
                | TokenKind::Float(_)
                | TokenKind::Str(_)
                | TokenKind::Sarili
                | TokenKind::Totoo
                | TokenKind::Mali
                | TokenKind::Biyakin
                | TokenKind::Ituloy
                | TokenKind::Ibalik
        )
    }

    /// Map a word to its keyword token, if it is one.
    pub fn keyword(word: &str) -> Option<Self> {
        Some(match word {
            "ang" => TokenKind::Ang,
            "paraan" => TokenKind::Paraan,
            "kung" => TokenKind::Kung,
            "kundi" => TokenKind::Kundi,
            "kungwala" => TokenKind::Kungwala,
            "habang" => TokenKind::Habang,
            "bawat" => TokenKind::Bawat,
            "sa" => TokenKind::Sa,
            "biyakin" => TokenKind::Biyakin,
            "ituloy" => TokenKind::Ituloy,
            "ibalik" => TokenKind::Ibalik,
            "klase" => TokenKind::Klase,
            "kunin" => TokenKind::Kunin,
            "sarili" => TokenKind::Sarili,
            "totoo" => TokenKind::Totoo,
            "mali" => TokenKind::Mali,
            "at" => TokenKind::At,
            "o" => TokenKind::O,
            "di" => TokenKind::Di,
            _ => return None,
        })
    }
}
