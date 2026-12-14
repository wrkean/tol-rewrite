//! The Tol compiler and virtual machine.

pub mod analyzer;
pub mod builtins;
pub mod codegen;
pub mod diagnostics;
pub mod driver;
pub mod lexer;
pub mod module;
pub mod parser;
pub mod vm;

/// The version of the Tol language implemented by this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {
        assert_eq!(super::VERSION, env!("CARGO_PKG_VERSION"));
    }
}
