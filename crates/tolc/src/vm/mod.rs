//! The stack-based bytecode virtual machine.

pub mod chunk;
pub mod function;
pub mod opcode;
pub mod value;

use std::rc::Rc;

use crate::diagnostics::Span;
use chunk::Chunk;
use function::Function;
use opcode::OpCode;
use value::Value;

const MAX_FRAMES: usize = 256;

/// An error raised while executing bytecode.
#[derive(Debug, Clone)]
pub struct RuntimeError {
    pub message: String,
    pub span: Span,
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RuntimeError {}

/// What a finished run produced.
#[derive(Debug)]
pub struct VmResult {
    /// The value returned by the script.
    pub value: Value,
    /// Anything left on the value stack.
    pub stack: Vec<Value>,
    /// The final contents of the global slots.
    pub globals: Vec<Value>,
}

struct Frame {
    function: Rc<Function>,
    ip: usize,
    base: usize,
}

/// A stack-based virtual machine.
pub struct Vm {
    stack: Vec<Value>,
    globals: Vec<Value>,
    frames: Vec<Frame>,
}

impl Vm {
    pub fn new(globals: Vec<Value>) -> Self {
        Self {
            stack: Vec::new(),
            globals,
            frames: Vec::new(),
        }
    }

    /// Run a chunk to completion.
    pub fn run(mut self, chunk: Chunk) -> Result<VmResult, RuntimeError> {
        let script = Rc::new(Function::new("script", 0, chunk));
        self.frames.push(Frame {
            function: script,
            ip: 0,
            base: 0,
        });
        let mut ip = 0usize;

        loop {
            let function = self.frames.last().expect("frame").function.clone();
            let chunk = &function.chunk;
            let offset = ip;
            let span = || chunk.span_at(offset);
            let Some(byte) = chunk.code().get(ip).copied() else {
                return Err(runtime_error(span(), "biglang natapos ang bytecode"));
            };
            ip += 1;
            let op = OpCode::try_from(byte)
                .map_err(|byte| runtime_error(span(), format!("hindi kilalang opcode: {byte}")))?;

            match op {
                OpCode::Constant => {
                    let index = read_u16(chunk, &mut ip);
                    let value = chunk.constant(index).cloned().ok_or_else(|| {
                        runtime_error(span(), format!("wala ang constant na {index}"))
                    })?;
                    self.push(value);
                }
                OpCode::Null => self.push(Value::Null),
                OpCode::True => self.push(Value::Bool(true)),
                OpCode::False => self.push(Value::Bool(false)),
                OpCode::Pop => {
                    self.pop(&span())?;
                }

                OpCode::GetLocal => {
                    let slot = read_byte(chunk, &mut ip) as usize;
                    let index = self.frame_base() + slot;
                    let value = self.stack.get(index).cloned().ok_or_else(|| {
                        runtime_error(span(), format!("wala ang local na slot {slot}"))
                    })?;
                    self.push(value);
                }
                OpCode::SetLocal => {
                    let slot = read_byte(chunk, &mut ip) as usize;
                    let value = self.peek(&span())?.clone();
                    let index = self.frame_base() + slot;
                    let Some(target) = self.stack.get_mut(index) else {
                        return Err(runtime_error(
                            span(),
                            format!("wala ang local na slot {slot}"),
                        ));
                    };
                    *target = value;
                }
                OpCode::GetGlobal => {
                    let index = read_u16(chunk, &mut ip) as usize;
                    let value = self.globals.get(index).cloned().ok_or_else(|| {
                        runtime_error(span(), format!("wala ang global na slot {index}"))
                    })?;
                    self.push(value);
                }
                OpCode::SetGlobal => {
                    let index = read_u16(chunk, &mut ip) as usize;
                    let value = self.peek(&span())?.clone();
                    let Some(target) = self.globals.get_mut(index) else {
                        return Err(runtime_error(
                            span(),
                            format!("wala ang global na slot {index}"),
                        ));
                    };
                    *target = value;
                }

                OpCode::GetField => {
                    let index = read_u16(chunk, &mut ip);
                    let name = match chunk.constant(index) {
                        Some(Value::Str(name)) => name.to_string(),
                        _ => return Err(runtime_error(span(), "mali ang pangalan ng field")),
                    };
                    let object = self.pop(&span())?;
                    let field = match &object {
                        Value::Module(module) => module.get(&name).cloned(),
                        _ => None,
                    };
                    let field = field.ok_or_else(|| {
                        runtime_error(
                            span(),
                            format!("wala ang `{name}` sa {}", object.type_name()),
                        )
                    })?;
                    self.push(field);
                }

                OpCode::Add | OpCode::Sub | OpCode::Mul | OpCode::Div | OpCode::Mod => {
                    let right = self.pop(&span())?;
                    let left = self.pop(&span())?;
                    let result = match op {
                        OpCode::Add => left.plus(right),
                        OpCode::Sub => left.minus(right),
                        OpCode::Mul => left.times(right),
                        OpCode::Div => left.divide(right),
                        OpCode::Mod => left.modulo(right),
                        _ => unreachable!("matched above"),
                    };
                    self.push(result.map_err(|error| runtime_error(span(), error.message))?);
                }
                OpCode::Neg => {
                    let value = self.pop(&span())?;
                    self.push(
                        value
                            .negate()
                            .map_err(|error| runtime_error(span(), error.message))?,
                    );
                }
                OpCode::Not => {
                    let value = self.pop(&span())?;
                    self.push(
                        value
                            .logical_not()
                            .map_err(|error| runtime_error(span(), error.message))?,
                    );
                }

                OpCode::Equal => {
                    let right = self.pop(&span())?;
                    let left = self.pop(&span())?;
                    self.push(Value::Bool(left.equals(&right)));
                }
                OpCode::NotEqual => {
                    let right = self.pop(&span())?;
                    let left = self.pop(&span())?;
                    self.push(Value::Bool(!left.equals(&right)));
                }
                OpCode::Greater | OpCode::GreaterEqual | OpCode::Less | OpCode::LessEqual => {
                    let right = self.pop(&span())?;
                    let left = self.pop(&span())?;
                    let ordering = left
                        .compare(&right)
                        .map_err(|error| runtime_error(span(), error.message))?;
                    let result = match op {
                        OpCode::Greater => ordering.is_gt(),
                        OpCode::GreaterEqual => ordering.is_ge(),
                        OpCode::Less => ordering.is_lt(),
                        OpCode::LessEqual => ordering.is_le(),
                        _ => unreachable!("matched above"),
                    };
                    self.push(Value::Bool(result));
                }

                OpCode::Jump => {
                    ip = read_u16(chunk, &mut ip) as usize;
                }
                OpCode::JumpIfFalse => {
                    let target = read_u16(chunk, &mut ip) as usize;
                    let value = self.pop(&span())?;
                    let condition = value
                        .as_bool()
                        .map_err(|error| runtime_error(span(), error.message))?;
                    if !condition {
                        ip = target;
                    }
                }
                OpCode::JumpIfTrue => {
                    let target = read_u16(chunk, &mut ip) as usize;
                    let value = self.pop(&span())?;
                    let condition = value
                        .as_bool()
                        .map_err(|error| runtime_error(span(), error.message))?;
                    if condition {
                        ip = target;
                    }
                }

                OpCode::Call => {
                    let argc = read_byte(chunk, &mut ip) as usize;
                    let callee_index = self
                        .stack
                        .len()
                        .checked_sub(argc + 1)
                        .ok_or_else(|| runtime_error(span(), "kulang ang laman ng stack"))?;
                    let callee = self.stack[callee_index].clone();

                    match callee {
                        Value::NativeFunction(function) => {
                            let args: Vec<Value> = self.stack[callee_index + 1..].to_vec();
                            self.stack.truncate(callee_index);
                            let result = function
                                .call(&args)
                                .map_err(|message| runtime_error(span(), message))?;
                            self.push(result);
                        }
                        Value::Function(function) => {
                            if argc != function.arity {
                                return Err(runtime_error(
                                    span(),
                                    format!(
                                        "ang `{}` ay tumatanggap ng {} na argumento, nakuha ang {argc}",
                                        function.name, function.arity
                                    ),
                                ));
                            }
                            if self.frames.len() >= MAX_FRAMES {
                                return Err(runtime_error(span(), "sobrang lalim ng tawag"));
                            }
                            self.frames.last_mut().expect("frame").ip = ip;
                            self.frames.push(Frame {
                                function,
                                ip: 0,
                                base: callee_index,
                            });
                            ip = 0;
                        }
                        other => {
                            return Err(runtime_error(
                                span(),
                                format!("hindi pwedeng tawagin ang {}", other.type_name()),
                            ));
                        }
                    }
                }
                OpCode::Return => {
                    let value = self.pop(&span())?;
                    let frame = self.frames.pop().expect("frame");
                    self.stack.truncate(frame.base);
                    self.push(value);

                    if let Some(caller) = self.frames.last() {
                        ip = caller.ip;
                    } else {
                        let value = self.stack.pop().unwrap_or(Value::Null);
                        return Ok(VmResult {
                            value,
                            stack: self.stack,
                            globals: self.globals,
                        });
                    }
                }
            }
        }
    }

    fn push(&mut self, value: Value) {
        self.stack.push(value);
    }

    fn frame_base(&self) -> usize {
        self.frames.last().map_or(0, |frame| frame.base)
    }

    fn pop(&mut self, span: &Span) -> Result<Value, RuntimeError> {
        self.stack
            .pop()
            .ok_or_else(|| runtime_error(span.clone(), "kulang ang laman ng stack"))
    }

    fn peek(&self, span: &Span) -> Result<&Value, RuntimeError> {
        self.stack
            .last()
            .ok_or_else(|| runtime_error(span.clone(), "kulang ang laman ng stack"))
    }
}

fn runtime_error(span: Span, message: impl Into<String>) -> RuntimeError {
    RuntimeError {
        message: message.into(),
        span,
    }
}

fn read_byte(chunk: &Chunk, ip: &mut usize) -> u8 {
    let byte = chunk.code()[*ip];
    *ip += 1;
    byte
}

fn read_u16(chunk: &Chunk, ip: &mut usize) -> u16 {
    let high = read_byte(chunk, ip) as u16;
    let low = read_byte(chunk, ip) as u16;
    (high << 8) | low
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(chunk: &Chunk) -> Result<VmResult, RuntimeError> {
        Vm::new(Vec::new()).run(chunk.clone())
    }

    #[test]
    fn adds_numbers() {
        let mut chunk = Chunk::default();
        chunk.write(OpCode::Constant, 0..1);
        let one = chunk.add_constant(Value::Int(1));
        chunk.write_u16(one, 0..1);
        chunk.write(OpCode::Constant, 2..3);
        let two = chunk.add_constant(Value::Int(2));
        chunk.write_u16(two, 2..3);
        chunk.write(OpCode::Add, 4..9);
        chunk.write(OpCode::Return, 4..9);

        assert_eq!(run(&chunk).unwrap().value, Value::Int(3));
    }

    #[test]
    fn jumps_skip_code() {
        let mut chunk = Chunk::default();
        chunk.write(OpCode::False, 0..1);
        chunk.write(OpCode::JumpIfFalse, 0..1);
        let jump = chunk.len();
        chunk.write_u16(0, 0..1);
        chunk.write(OpCode::True, 2..3);
        chunk.write(OpCode::Return, 2..3);

        let target = chunk.len();
        chunk.patch_u16(jump, target as u16);
        chunk.write(OpCode::Null, 2..3);
        chunk.write(OpCode::Return, 2..3);

        assert_eq!(run(&chunk).unwrap().value, Value::Null);
    }

    #[test]
    fn reports_invalid_operands_with_span() {
        let mut chunk = Chunk::default();
        chunk.write(OpCode::Constant, 5..10);
        let text = chunk.add_constant(Value::str("a"));
        chunk.write_u16(text, 5..10);
        chunk.write(OpCode::Constant, 11..13);
        let one = chunk.add_constant(Value::Int(1));
        chunk.write_u16(one, 11..13);
        chunk.write(OpCode::Sub, 14..20);
        chunk.write(OpCode::Return, 14..20);

        let error = run(&chunk).unwrap_err();
        assert_eq!(error.span, 14..20);
        assert!(error.message.contains("`-`"));
    }
}
