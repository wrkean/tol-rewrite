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

    /// Push a local: `u8` slot.
    GetLocal,
    /// Store the top of the stack in a local: `u8` slot.
    SetLocal,
    /// Push a global: `u16` index.
    GetGlobal,
    /// Store the top of the stack in a global: `u16` index.
    SetGlobal,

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

    /// Call a function: `u8` argument count.
    Call,
    /// Return from the current function.
    Return,
}

impl From<OpCode> for u8 {
    fn from(op: OpCode) -> Self {
        op as u8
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
            OpCode::GetLocal,
            OpCode::SetLocal,
            OpCode::GetGlobal,
            OpCode::SetGlobal,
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
            OpCode::Call,
            OpCode::Return,
        ];

        let mut seen = std::collections::HashSet::new();
        for op in ops {
            assert!(seen.insert(u8::from(op)), "duplicate opcode for {op:?}");
        }
    }
}
