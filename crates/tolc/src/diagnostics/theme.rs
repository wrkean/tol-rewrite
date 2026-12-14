//! The Tol look for diagnostics: heavy frames, angled file markers, and
//! Tagalog severity words.

use miette::{GraphicalTheme, ThemeCharacters, ThemeStyles};

fn characters() -> ThemeCharacters {
    ThemeCharacters {
        hbar: '━',
        vbar: '┃',
        xbar: '╋',
        vbar_break: '┊',
        uarrow: '▲',
        rarrow: '▶',
        ltop: '┏',
        mtop: '┳',
        rtop: '┓',
        lbot: '┗',
        rbot: '┛',
        mbot: '┻',
        lbox: '⟨',
        rbox: '⟩',
        lcross: '┣',
        rcross: '┫',
        underbar: '┳',
        underline: '━',
        error: "Mali:".into(),
        warning: "Babala:".into(),
        advice: "Paalala:".into(),
    }
}

/// The Tol diagnostic theme. Color is only used when the output is a terminal.
pub fn tol_theme(color: bool) -> GraphicalTheme {
    GraphicalTheme {
        characters: characters(),
        styles: if color {
            ThemeStyles::ansi()
        } else {
            ThemeStyles::none()
        },
    }
}
