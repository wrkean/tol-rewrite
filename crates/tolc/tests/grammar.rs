//! Checks that every Tol snippet in `docs/grammar.md` still matches the parser.
//!
//! A plain `tol` fence must lex and parse cleanly; a `tol,error` fence must
//! fail somewhere in that pipeline.

use std::{fs, path::Path};

use tolc::{lexer, parser};

struct Example {
    should_parse: bool,
    source: String,
}

fn examples(document: &str) -> Vec<Example> {
    let mut examples = Vec::new();
    let mut lines = document.lines();

    while let Some(line) = lines.next() {
        let Some(info) = line.trim().strip_prefix("```") else {
            continue;
        };
        let info = info.trim();
        if info != "tol" && info != "tol,error" {
            // Skip non-Tol fences, but consume their contents.
            if !info.is_empty() {
                for content in lines.by_ref() {
                    if content.trim() == "```" {
                        break;
                    }
                }
            }
            continue;
        }

        let mut source = String::new();
        for content in lines.by_ref() {
            if content.trim() == "```" {
                break;
            }
            source.push_str(content);
            source.push('\n');
        }

        examples.push(Example {
            should_parse: info == "tol",
            source,
        });
    }

    examples
}

#[test]
fn grammar_examples_match_the_parser() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/grammar.md");
    let document = fs::read_to_string(&path).expect("read docs/grammar.md");
    let examples = examples(&document);

    assert!(examples.len() >= 10, "not enough grammar examples");

    for example in examples {
        let lexed = lexer::lex(&example.source);
        let parsed = if lexed.diagnostics.is_empty() {
            Some(parser::parse(lexed.tokens))
        } else {
            None
        };
        let ok = lexed.diagnostics.is_empty()
            && parsed
                .as_ref()
                .is_some_and(|parsed| parsed.diagnostics.is_empty());

        assert_eq!(
            ok, example.should_parse,
            "grammar example mismatch (expected ok = {}):\n{}",
            example.should_parse, example.source
        );
    }
}
