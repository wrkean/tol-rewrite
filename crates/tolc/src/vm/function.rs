//! Compiled functions.

use super::chunk::Chunk;

/// A compiled Tol function, or the script itself.
#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub arity: usize,
    pub chunk: Chunk,
}

impl Function {
    pub fn new(name: impl Into<String>, arity: usize, chunk: Chunk) -> Self {
        Self {
            name: name.into(),
            arity,
            chunk,
        }
    }
}

impl PartialEq for Function {
    fn eq(&self, other: &Self) -> bool {
        // The chunk is code, not identity: two functions with the same name and
        // arity are considered the same for value comparison.
        self.name == other.name && self.arity == other.arity
    }
}
