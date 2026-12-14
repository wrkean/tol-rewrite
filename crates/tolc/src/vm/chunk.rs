//! A compiled chunk of bytecode.

use super::{opcode::OpCode, value::Value};

/// A run of bytes that share one source line.
#[derive(Debug, Clone, Copy)]
struct LineRun {
    offset: usize,
    line: usize,
}

/// Bytecode plus its constant pool and source-line mapping.
#[derive(Debug, Clone, Default)]
pub struct Chunk {
    code: Vec<u8>,
    constants: Vec<Value>,
    lines: Vec<LineRun>,
}

impl Chunk {
    /// Append an instruction with no operands.
    pub fn write(&mut self, op: OpCode, line: usize) {
        self.write_byte(op.into(), line);
    }

    /// Append one raw byte.
    pub fn write_byte(&mut self, byte: u8, line: usize) {
        if self.lines.last().is_none_or(|run| run.line != line) {
            self.lines.push(LineRun {
                offset: self.code.len(),
                line,
            });
        }
        self.code.push(byte);
    }

    /// Append a `u16` operand (big-endian).
    pub fn write_u16(&mut self, value: u16, line: usize) {
        self.write_byte((value >> 8) as u8, line);
        self.write_byte((value & 0xff) as u8, line);
    }

    /// Add a constant and return its index.
    pub fn add_constant(&mut self, value: Value) -> u16 {
        let index = u16::try_from(self.constants.len()).expect("constant pool overflow");
        self.constants.push(value);
        index
    }

    pub fn code(&self) -> &[u8] {
        &self.code
    }

    pub fn constants(&self) -> &[Value] {
        &self.constants
    }

    pub fn constant(&self, index: u16) -> Option<&Value> {
        self.constants.get(index as usize)
    }

    pub fn len(&self) -> usize {
        self.code.len()
    }

    pub fn is_empty(&self) -> bool {
        self.code.is_empty()
    }

    /// The source line of the instruction at `offset`.
    pub fn line_at(&self, offset: usize) -> usize {
        self.lines
            .iter()
            .rev()
            .find(|run| run.offset <= offset)
            .map_or(0, |run| run.line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_code_constants_and_lines() {
        let mut chunk = Chunk::default();
        chunk.write(OpCode::Constant, 1);
        let index = chunk.add_constant(Value::Int(42));
        chunk.write_u16(index, 1);
        chunk.write(OpCode::Return, 2);

        assert_eq!(
            chunk.code(),
            &[u8::from(OpCode::Constant), 0, 0, u8::from(OpCode::Return)]
        );
        assert_eq!(chunk.constant(0), Some(&Value::Int(42)));
        assert_eq!(chunk.line_at(0), 1);
        assert_eq!(chunk.line_at(2), 1);
        assert_eq!(chunk.line_at(3), 2);
    }

    #[test]
    fn records_one_line_run_per_line() {
        let mut chunk = Chunk::default();
        chunk.write(OpCode::Null, 7);
        chunk.write(OpCode::Pop, 7);
        chunk.write(OpCode::Null, 8);
        assert_eq!(chunk.lines.len(), 2);
    }
}
