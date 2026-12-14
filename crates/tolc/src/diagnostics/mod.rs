//! Diagnostic types and rendering.
//!
//! Every user-facing message is written in Tagalog. A [`Diagnostic`] carries a
//! severity, a message, one or more labelled spans, and an optional help note.
//! Rendering goes through `miette` so the source line and the span underline are
//! always shown together.

use std::{error::Error, fmt};

pub mod theme;

/// A byte range into a source file.
pub type Span = std::ops::Range<usize>;

/// How serious a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Note,
}

impl Severity {
    fn label(self) -> &'static str {
        match self {
            Severity::Error => "mali",
            Severity::Warning => "babala",
            Severity::Note => "paalala",
        }
    }

    fn to_miette(self) -> miette::Severity {
        match self {
            Severity::Error => miette::Severity::Error,
            Severity::Warning => miette::Severity::Warning,
            Severity::Note => miette::Severity::Advice,
        }
    }
}

/// A span with a message attached to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub span: Span,
    pub message: String,
}

/// A compiler or runtime message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub labels: Vec<Label>,
    pub help: Option<String>,
    /// The file this diagnostic came from, when it is not the entry file.
    pub file: Option<String>,
}

impl Diagnostic {
    pub fn new(severity: Severity, message: impl Into<String>) -> Self {
        Self {
            severity,
            message: message.into(),
            labels: Vec::new(),
            help: None,
            file: None,
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self::new(Severity::Error, message)
    }

    pub fn warning(message: impl Into<String>) -> Self {
        Self::new(Severity::Warning, message)
    }

    pub fn note(message: impl Into<String>) -> Self {
        Self::new(Severity::Note, message)
    }

    /// Attach a labelled span.
    #[must_use]
    pub fn with_label(mut self, span: Span, message: impl Into<String>) -> Self {
        self.labels.push(Label {
            span,
            message: message.into(),
        });
        self
    }

    /// Attach a help note.
    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Attach the file this diagnostic came from.
    #[must_use]
    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    /// Render the diagnostic against its source text.
    ///
    /// The output has no colour codes so it is deterministic in tests and when
    /// redirected to a file.
    pub fn render(&self, source_name: &str, source: &str) -> String {
        let report = Renderable {
            severity: self.severity,
            message: self.message.clone(),
            labels: self
                .labels
                .iter()
                .map(|label| {
                    miette::LabeledSpan::new_with_span(
                        Some(label.message.clone()),
                        (label.span.start, label.span.len()),
                    )
                })
                .collect(),
            help: self.help.clone(),
            source: miette::NamedSource::new(source_name, source.to_string()),
        };

        use std::io::IsTerminal;

        let theme = if std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
            theme::tol_theme(true)
        } else {
            theme::tol_theme(false)
        };
        let handler = miette::GraphicalReportHandler::new_themed(theme);
        let mut out = String::new();
        if handler.render_report(&mut out, &report).is_err() {
            return format!("{}: {}\n", self.severity.label(), self.message);
        }
        out
    }
}

/// The `miette`-facing view of a [`Diagnostic`].
struct Renderable {
    severity: Severity,
    message: String,
    labels: Vec<miette::LabeledSpan>,
    help: Option<String>,
    source: miette::NamedSource<String>,
}

impl fmt::Display for Renderable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl fmt::Debug for Renderable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Diagnostic")
            .field("severity", &self.severity)
            .field("message", &self.message)
            .finish_non_exhaustive()
    }
}

impl Error for Renderable {}

impl miette::Diagnostic for Renderable {
    fn severity(&self) -> Option<miette::Severity> {
        Some(self.severity.to_miette())
    }

    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        Some(&self.source)
    }

    fn labels(&self) -> Option<Box<dyn Iterator<Item = miette::LabeledSpan> + '_>> {
        Some(Box::new(self.labels.iter().cloned()))
    }

    fn help(&self) -> Option<Box<dyn fmt::Display + '_>> {
        self.help
            .as_ref()
            .map(|help| Box::new(help) as Box<dyn fmt::Display>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_message_label_and_source() {
        let source = "ang x = 1\n";
        let diagnostic = Diagnostic::error("hindi kilala ang pangalan na `y`")
            .with_label(0..3, "dito ang problema");

        let rendered = diagnostic.render("test.tol", source);

        assert!(rendered.contains("hindi kilala ang pangalan"), "{rendered}");
        assert!(rendered.contains("dito ang problema"), "{rendered}");
        assert!(rendered.contains("ang x = 1"), "{rendered}");
    }

    #[test]
    fn renders_help() {
        let diagnostic =
            Diagnostic::error("mali ang operasyon").with_help("gamitin ang `+` sa mga numero");

        let rendered = diagnostic.render("test.tol", "1 + \"a\"\n");

        assert!(
            rendered.contains("gamitin ang `+` sa mga numero"),
            "{rendered}"
        );
    }

    #[test]
    fn keeps_label_spans() {
        let diagnostic = Diagnostic::warning("m").with_label(2..5, "l");
        assert_eq!(diagnostic.labels[0].span, 2..5);
        assert_eq!(diagnostic.severity, Severity::Warning);
    }

    #[test]
    fn renders_with_the_tol_theme() {
        let rendered = Diagnostic::error("may mali")
            .with_label(0..3, "dito")
            .render("test.tol", "abc");
        assert!(rendered.contains("Mali:"), "{rendered}");
        assert!(rendered.contains('┏'), "{rendered}");
        assert!(rendered.contains('┗'), "{rendered}");
    }

    #[test]
    fn renders_without_labels() {
        let rendered = Diagnostic::note("walang label").render("test.tol", "");
        assert!(rendered.contains("walang label"), "{rendered}");
    }
}
