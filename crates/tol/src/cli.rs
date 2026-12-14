use std::path::{Path, PathBuf};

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
