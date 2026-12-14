//! A compiled chunk of bytecode.

use crate::diagnostics::Span;

use super::{opcode::OpCode, value::Value};

/// A run of bytes that share one source span.
#[derive(Debug, Clone)]
struct SpanRun {
    offset: usize,
    span: Span,
}

/// Bytecode plus its constant pool and source-span mapping.
#[derive(Debug, Clone, Default)]
pub struct Chunk {
    code: Vec<u8>,
    constants: Vec<Value>,
    spans: Vec<SpanRun>,
}

impl Chunk {
    /// Append an instruction with no operands.
    pub fn write(&mut self, op: OpCode, span: Span) {
        self.write_byte(op.into(), span);
    }

    /// Append one raw byte.
    pub fn write_byte(&mut self, byte: u8, span: Span) {
        if self.spans.last().is_none_or(|run| run.span != span) {
            self.spans.push(SpanRun {
                offset: self.code.len(),
                span,
            });
        }
        self.code.push(byte);
    }

    /// Append a `u16` operand (big-endian).
    pub fn write_u16(&mut self, value: u16, span: Span) {
        self.write_byte((value >> 8) as u8, span.clone());
        self.write_byte((value & 0xff) as u8, span);
    }

    /// Overwrite a previously written `u16` operand.
    pub fn patch_u16(&mut self, offset: usize, value: u16) {
        self.code[offset] = (value >> 8) as u8;
        self.code[offset + 1] = (value & 0xff) as u8;
    }

    /// Add a constant and return its index, or `None` when the pool is full.
    pub fn add_constant(&mut self, value: Value) -> Option<u16> {
        let index = u16::try_from(self.constants.len()).ok()?;
        self.constants.push(value);
        Some(index)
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

    /// The source span of the instruction at `offset`.
    pub fn span_at(&self, offset: usize) -> Span {
        self.spans
            .iter()
            .rev()
            .find(|run| run.offset <= offset)
            .map_or(0..0, |run| run.span.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_code_constants_and_spans() {
        let mut chunk = Chunk::default();
        chunk.write(OpCode::Constant, 0..3);
        let index = chunk.add_constant(Value::Int(42)).expect("constant");
        chunk.write_u16(index, 0..3);
        chunk.write(OpCode::Return, 10..16);

        assert_eq!(
            chunk.code(),
            &[u8::from(OpCode::Constant), 0, 0, u8::from(OpCode::Return)]
        );
        assert_eq!(chunk.constant(0), Some(&Value::Int(42)));
        assert_eq!(chunk.span_at(0), 0..3);
        assert_eq!(chunk.span_at(2), 0..3);
        assert_eq!(chunk.span_at(3), 10..16);
    }

    #[test]
    fn records_one_span_run_per_span() {
        let mut chunk = Chunk::default();
        chunk.write(OpCode::Null, 0..1);
        chunk.write(OpCode::Pop, 0..1);
        chunk.write(OpCode::Null, 1..2);
        assert_eq!(chunk.spans.len(), 2);
    }

    #[test]
    fn patches_operands() {
        let mut chunk = Chunk::default();
        chunk.write(OpCode::Jump, 0..1);
        chunk.write_u16(0, 0..1);
        chunk.patch_u16(1, 300);
        assert_eq!(chunk.code(), &[u8::from(OpCode::Jump), 1, 44]);
    }
}
