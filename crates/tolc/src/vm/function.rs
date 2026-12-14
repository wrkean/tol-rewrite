//! Compiled functions, closures, and upvalues.

use std::{cell::RefCell, fmt, rc::Rc};

use super::chunk::Chunk;
use super::value::Value;

/// A compiled Tol function, or the script itself.
#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub arity: usize,
    pub upvalue_count: usize,
    /// The module whose globals this function reads and writes.
    pub module_id: usize,
    pub chunk: Rc<Chunk>,
}

impl Function {
    pub fn new(
        name: impl Into<String>,
        arity: usize,
        upvalue_count: usize,
        module_id: usize,
        chunk: Chunk,
    ) -> Self {
        Self {
            name: name.into(),
            arity,
            upvalue_count,
            module_id,
            chunk: Rc::new(chunk),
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

/// A runtime cell shared by a closure and the stack slot it captures.
///
/// While the captured slot is alive on the stack the upvalue is *open* and
/// points at it. When the slot goes away (end of scope or return) the value is
/// copied into the upvalue and it becomes *closed*.
#[derive(Debug)]
pub struct Upvalue {
    open: Option<usize>,
    closed: Value,
}

impl Upvalue {
    pub fn new(stack_index: usize) -> Self {
        Self {
            open: Some(stack_index),
            closed: Value::Null,
        }
    }

    pub fn read(&self, stack: &[Value]) -> Value {
        match self.open {
            Some(index) => stack.get(index).cloned().unwrap_or(Value::Null),
            None => self.closed.clone(),
        }
    }

    pub fn write(&mut self, stack: &mut [Value], value: Value) {
        match self.open {
            Some(index) => stack[index] = value,
            None => self.closed = value,
        }
    }

    /// Copy the value out of the stack and stop pointing at it.
    pub fn close(&mut self, stack: &[Value]) {
        if let Some(index) = self.open.take() {
            self.closed = stack.get(index).cloned().unwrap_or(Value::Null);
        }
    }
}

impl PartialEq for Upvalue {
    fn eq(&self, other: &Self) -> bool {
        self.open == other.open && self.closed == other.closed
    }
}

/// A function together with the upvalues it captured.
#[derive(Debug)]
pub struct Closure {
    pub function: Rc<Function>,
    pub upvalues: Vec<Rc<RefCell<Upvalue>>>,
}

impl Closure {
    pub fn new(function: Rc<Function>, upvalues: Vec<Rc<RefCell<Upvalue>>>) -> Self {
        Self { function, upvalues }
    }
}

impl PartialEq for Closure {
    fn eq(&self, other: &Self) -> bool {
        self.function == other.function && self.upvalues.len() == other.upvalues.len()
    }
}

impl fmt::Display for Closure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<paraan {}>", self.function.name)
    }
}
