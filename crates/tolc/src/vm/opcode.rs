//! Bytecode instructions.
//!
//! An instruction is one byte ([`OpCode`]) optionally followed by operands.
//! Multi-byte operands are big-endian.

/// A bytecode instruction.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpCode {
    /// Push a constant: `u16` index into the chunk's constant pool.
    Constant,
    /// Push `wala`.
    Null,
    /// Push `totoo`.
    True,
    /// Push `mali`.
    False,
    /// Discard the top of the stack.
    Pop,
    /// Close the upvalue pointing at the top of the stack.
    CloseUpvalue,

    /// Push a local: `u8` slot.
    GetLocal,
    /// Store the top of the stack in a local: `u8` slot.
    SetLocal,
    /// Push an upvalue: `u8` index.
    GetUpvalue,
    /// Store the top of the stack in an upvalue: `u8` index.
    SetUpvalue,
    /// Push a global: `u16` index.
    GetGlobal,
    /// Store the top of the stack in a global: `u16` index.
    SetGlobal,
    /// Load a module and push its namespace object: `u16` module id.
    Import,
    /// Push a standard library module: `u16` index of its name constant.
    ImportStd,
    /// Replace the top of the stack with a field of the value below it:
    /// `u16` index of the field name in the constant pool.
    GetField,
    /// Set a field on an instance: `u16` name constant. The stack is
    /// `instance`, `value`; the value stays.
    SetField,
    /// Build a class: `u16` class-name constant, `u8` method count, then one
    /// `u16` name constant per method. The method closures are on the stack.
    Class,
    /// Build a list from the top `u16` values.
    BuildList,
    /// Build a list from a value and a size: value then size.
    ListInit,
    /// Replace `object` and `index` with `object[index]`.
    IndexGet,
    /// Store a value: stack is `object`, `index`, `value`.
    IndexSet,
    /// Call a method: `u16` name constant, then `u8` argument count.
    Invoke,
    /// Build a range from two numbers: `u8` 1 if inclusive, 0 otherwise.
    MakeRange,
    /// Replace the top value with an iterator over it.
    IterInit,
    /// Advance the iterator on top of the stack, pushing the next value, or
    /// jump to the `u16` target when it is exhausted.
    IterNext,

    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Neg,
    Not,

    Equal,
    NotEqual,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,

    /// Unconditional jump: `u16` absolute target.
    Jump,
    /// Pop and jump if the value is `mali`: `u16` absolute target.
    JumpIfFalse,
    /// Pop and jump if the value is `totoo`: `u16` absolute target.
    JumpIfTrue,

    /// Call a function: `u8` argument count.
    Call,
    /// Create a closure from a function constant (`u16` index) followed by
    /// two bytes per upvalue: `is_local` and the index.
    Closure,
    /// Return from the current function.
    Return,
}

impl From<OpCode> for u8 {
    fn from(op: OpCode) -> Self {
        op as u8
    }
}

impl TryFrom<u8> for OpCode {
    type Error = u8;

    fn try_from(byte: u8) -> Result<Self, Self::Error> {
        Ok(match byte {
            b if b == Self::Constant as u8 => Self::Constant,
            b if b == Self::Null as u8 => Self::Null,
            b if b == Self::True as u8 => Self::True,
            b if b == Self::False as u8 => Self::False,
            b if b == Self::Pop as u8 => Self::Pop,
            b if b == Self::CloseUpvalue as u8 => Self::CloseUpvalue,
            b if b == Self::GetLocal as u8 => Self::GetLocal,
            b if b == Self::SetLocal as u8 => Self::SetLocal,
            b if b == Self::GetUpvalue as u8 => Self::GetUpvalue,
            b if b == Self::SetUpvalue as u8 => Self::SetUpvalue,
            b if b == Self::GetGlobal as u8 => Self::GetGlobal,
            b if b == Self::SetGlobal as u8 => Self::SetGlobal,
            b if b == Self::Import as u8 => Self::Import,
            b if b == Self::ImportStd as u8 => Self::ImportStd,
            b if b == Self::GetField as u8 => Self::GetField,
            b if b == Self::SetField as u8 => Self::SetField,
            b if b == Self::Class as u8 => Self::Class,
            b if b == Self::BuildList as u8 => Self::BuildList,
            b if b == Self::ListInit as u8 => Self::ListInit,
            b if b == Self::IndexGet as u8 => Self::IndexGet,
            b if b == Self::IndexSet as u8 => Self::IndexSet,
            b if b == Self::Invoke as u8 => Self::Invoke,
            b if b == Self::MakeRange as u8 => Self::MakeRange,
            b if b == Self::IterInit as u8 => Self::IterInit,
            b if b == Self::IterNext as u8 => Self::IterNext,
            b if b == Self::Add as u8 => Self::Add,
            b if b == Self::Sub as u8 => Self::Sub,
            b if b == Self::Mul as u8 => Self::Mul,
            b if b == Self::Div as u8 => Self::Div,
            b if b == Self::Mod as u8 => Self::Mod,
            b if b == Self::Neg as u8 => Self::Neg,
            b if b == Self::Not as u8 => Self::Not,
            b if b == Self::Equal as u8 => Self::Equal,
            b if b == Self::NotEqual as u8 => Self::NotEqual,
            b if b == Self::Greater as u8 => Self::Greater,
            b if b == Self::GreaterEqual as u8 => Self::GreaterEqual,
            b if b == Self::Less as u8 => Self::Less,
            b if b == Self::LessEqual as u8 => Self::LessEqual,
            b if b == Self::Jump as u8 => Self::Jump,
            b if b == Self::JumpIfFalse as u8 => Self::JumpIfFalse,
            b if b == Self::JumpIfTrue as u8 => Self::JumpIfTrue,
            b if b == Self::Call as u8 => Self::Call,
            b if b == Self::Closure as u8 => Self::Closure,
            b if b == Self::Return as u8 => Self::Return,
            other => return Err(other),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opcodes_have_distinct_bytes() {
        let ops = [
            OpCode::Constant,
            OpCode::Null,
            OpCode::True,
            OpCode::False,
            OpCode::Pop,
            OpCode::CloseUpvalue,
            OpCode::GetLocal,
            OpCode::SetLocal,
            OpCode::GetUpvalue,
            OpCode::SetUpvalue,
            OpCode::GetGlobal,
            OpCode::SetGlobal,
            OpCode::Import,
            OpCode::ImportStd,
            OpCode::GetField,
            OpCode::SetField,
            OpCode::Class,
            OpCode::BuildList,
            OpCode::ListInit,
            OpCode::IndexGet,
            OpCode::IndexSet,
            OpCode::Invoke,
            OpCode::MakeRange,
            OpCode::IterInit,
            OpCode::IterNext,
            OpCode::Add,
            OpCode::Sub,
            OpCode::Mul,
            OpCode::Div,
            OpCode::Mod,
            OpCode::Neg,
            OpCode::Not,
            OpCode::Equal,
            OpCode::NotEqual,
            OpCode::Greater,
            OpCode::GreaterEqual,
            OpCode::Less,
            OpCode::LessEqual,
            OpCode::Jump,
            OpCode::JumpIfFalse,
            OpCode::JumpIfTrue,
            OpCode::Call,
            OpCode::Closure,
            OpCode::Return,
        ];

        let mut seen = std::collections::HashSet::new();
        for op in ops {
            assert!(seen.insert(u8::from(op)), "duplicate opcode for {op:?}");
        }
    }
}
