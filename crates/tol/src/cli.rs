use std::path::PathBuf;

use clap::{Parser, Subcommand};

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
}

pub fn run() {
    let cli = Cli::parse();
    match cli.command {
        Command::Takbo { path } => takbo(&path),
    }
}

fn takbo(path: &PathBuf) {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("hindi mabasa ang {}: {error}", path.display());
            std::process::exit(1);
        }
    };

    let result = tolc::driver::run_source(&source);
    if !result.diagnostics.is_empty() {
        let name = path.display().to_string();
        for diagnostic in &result.diagnostics {
            eprint!("{}", diagnostic.render(&name, &source));
        }
        std::process::exit(1);
    }
}
