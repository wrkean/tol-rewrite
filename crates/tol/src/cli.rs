use clap::Parser;

/// Ang Tol programming language.
#[derive(Debug, Parser)]
#[command(name = "tol", version, about = "Ang Tol programming language")]
struct Cli {}

pub fn run() {
    let _cli = Cli::parse();
}
