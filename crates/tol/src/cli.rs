use std::{
    io::{self, BufRead, IsTerminal, Write},
    path::{Path, PathBuf},
};

use clap::{Parser, Subcommand};
use tolc::{driver::Session, vm::value::Value};

/// Ang Tol programming language.
#[derive(Debug, Parser)]
#[command(name = "tol", version, about = "Ang Tol programming language")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Patakbuhin ang isang .tol na file
    Takbo {
        /// Ang path ng file
        path: PathBuf,
    },
    /// Magbukas ng interactive na REPL
    Repl,
}

pub fn run() {
    let cli = Cli::parse();
    match cli.command {
        Command::Takbo { path } => takbo(&path),
        Command::Repl => repl(),
    }
}

fn takbo(path: &Path) {
    let result = tolc::driver::run_file(path);

    if !result.diagnostics.is_empty() {
        let fallback_name = path.display().to_string();
        for diagnostic in &result.diagnostics {
            let name = diagnostic
                .file
                .clone()
                .unwrap_or_else(|| fallback_name.clone());
            let source = result
                .sources
                .iter()
                .find(|file| file.name == name)
                .map(|file| file.source.as_str())
                .unwrap_or("");
            eprint!("{}", diagnostic.render(&name, source));
        }
        std::process::exit(1);
    }
}

fn repl() {
    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    let mut session = Session::new();
    let mut buffer = String::new();

    if interactive {
        println!(
            "Tol {} — i-type ang `:quit` para lumabas",
            env!("CARGO_PKG_VERSION")
        );
    }

    loop {
        if interactive {
            let prompt = if buffer.is_empty() { "tol> " } else { "...> " };
            print!("{prompt}");
            let _ = io::stdout().flush();
        }

        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) => {
                // End of input: run whatever is left.
                evaluate(&mut session, &mut buffer);
                break;
            }
            Ok(_) => {}
            Err(error) => {
                eprintln!("hindi mabasa ang input: {error}");
                break;
            }
        }

        if buffer.is_empty() {
            match line.trim() {
                ":quit" | ":q" | ":exit" => break,
                ":help" => {
                    println!("I-type ang Tol code. `:quit` para lumabas.");
                    continue;
                }
                _ => {}
            }
        }

        buffer.push_str(&line);
        if line.trim().is_empty() || !needs_more(&buffer) {
            evaluate(&mut session, &mut buffer);
        }
    }
}

/// Whether the buffer is still inside an indented block.
fn needs_more(buffer: &str) -> bool {
    let Some(last) = buffer.lines().rev().find(|line| !line.trim().is_empty()) else {
        return false;
    };
    last.trim_end().ends_with(':') || last.starts_with(' ') || last.starts_with('\t')
}

fn evaluate(session: &mut Session, buffer: &mut String) {
    let source = std::mem::take(buffer);
    if source.trim().is_empty() {
        return;
    }

    let result = session.eval(&source);
    for diagnostic in &result.diagnostics {
        eprint!("{}", diagnostic.render("<repl>", &source));
    }
    if let Some(value) = result.value
        && !matches!(value, Value::Null)
    {
        println!("{value}");
    }
}
