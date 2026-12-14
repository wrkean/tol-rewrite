//! The stack-based bytecode virtual machine.

pub mod chunk;
pub mod class;
pub mod function;
pub mod iterators;
pub mod list;
pub mod opcode;
pub mod range;
pub mod value;

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::{builtins::Module, diagnostics::Span};
use chunk::Chunk;
use class::{Class, Instance};
use function::{Closure, Function, Upvalue};
use iterators::TolIterator;
use list::List;
use opcode::OpCode;
use range::Range;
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
    closure: Rc<Closure>,
    ip: usize,
    base: usize,
    module_id: usize,
}

/// A compiled module and its global storage.
pub struct ModuleRuntime {
    pub name: String,
    pub function: Rc<Function>,
    pub global_names: Vec<String>,
}

/// A stack-based virtual machine.
pub struct Vm {
    stack: Vec<Value>,
    frames: Vec<Frame>,
    open_upvalues: Vec<(usize, Rc<RefCell<Upvalue>>)>,
    modules: Vec<ModuleRuntime>,
    /// All module globals flattened into one vector.
    globals: Vec<Value>,
    /// Where each module's globals start in `globals`.
    global_bases: Vec<usize>,
    loaded: HashMap<usize, Value>,
    /// Standard library modules, by import name.
    stdlib: HashMap<String, Value>,
}

impl Vm {
    pub fn new(
        modules: Vec<ModuleRuntime>,
        globals: Vec<Value>,
        stdlib: HashMap<String, Value>,
    ) -> Self {
        let mut global_bases = Vec::with_capacity(modules.len());
        let mut base = 0;
        for module in &modules {
            global_bases.push(base);
            base += module.global_names.len();
        }

        Self {
            stack: Vec::with_capacity(256),
            frames: Vec::with_capacity(16),
            open_upvalues: Vec::new(),
            modules,
            globals,
            global_bases,
            loaded: HashMap::new(),
            stdlib,
        }
    }

    /// Run the entry module to completion.
    pub fn run(mut self, entry: usize) -> Result<VmResult, RuntimeError> {
        let closure = Rc::new(Closure::new(
            self.modules[entry].function.clone(),
            Vec::new(),
        ));
        self.frames.push(Frame {
            closure,
            ip: 0,
            base: 0,
            module_id: entry,
        });

        let value = self.run_until(0)?.unwrap_or(Value::Null);
        let base = self.global_bases[entry];
        let len = self.modules[entry].global_names.len();
        Ok(VmResult {
            value,
            stack: self.stack,
            globals: self.globals[base..base + len].to_vec(),
        })
    }

    /// Run until the frame stack shrinks back to `stop_depth`.
    fn run_until(&mut self, stop_depth: usize) -> Result<Option<Value>, RuntimeError> {
        let mut ip = self.frames.last().map_or(0, |frame| frame.ip);
        let mut chunk = self
            .frames
            .last()
            .expect("frame")
            .closure
            .function
            .chunk
            .clone();
        let mut base = self.frames.last().map_or(0, |frame| frame.base);
        let mut global_base = self
            .global_bases
            .get(self.frames.last().map_or(0, |frame| frame.module_id))
            .copied()
            .unwrap_or(0);

        loop {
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
                    let index = read_u16(&chunk, &mut ip);
                    let value = chunk.constant(index).cloned().ok_or_else(|| {
                        runtime_error(span(), format!("wala ang constant na {index}"))
                    })?;
                    self.push(value);
                }
                OpCode::Null => self.push(Value::Null),
                OpCode::True => self.push(Value::Bool(true)),
                OpCode::False => self.push(Value::Bool(false)),
                OpCode::Pop => {
                    self.pop_at(&chunk, offset)?;
                }
                OpCode::CloseUpvalue => {
                    if let Some(last) = self.stack.len().checked_sub(1) {
                        self.close_upvalues(last);
                    }
                }

                OpCode::GetLocal => {
                    let slot = read_byte(&chunk, &mut ip) as usize;
                    let index = base + slot;
                    let value = self.stack.get(index).cloned().ok_or_else(|| {
                        runtime_error(span(), format!("wala ang local na slot {slot}"))
                    })?;
                    self.push(value);
                }
                OpCode::SetLocal => {
                    let slot = read_byte(&chunk, &mut ip) as usize;
                    let value = self.peek_at(&chunk, offset)?.clone();
                    let index = base + slot;
                    let Some(target) = self.stack.get_mut(index) else {
                        return Err(runtime_error(
                            span(),
                            format!("wala ang local na slot {slot}"),
                        ));
                    };
                    *target = value;
                }
                OpCode::GetUpvalue => {
                    let slot = read_byte(&chunk, &mut ip) as usize;
                    let upvalue = self
                        .frames
                        .last()
                        .expect("frame")
                        .closure
                        .upvalues
                        .get(slot)
                        .cloned()
                        .ok_or_else(|| runtime_error(span(), "wala ang upvalue"))?;
                    let value = upvalue.borrow().read(&self.stack);
                    self.push(value);
                }
                OpCode::SetUpvalue => {
                    let slot = read_byte(&chunk, &mut ip) as usize;
                    let upvalue = self
                        .frames
                        .last()
                        .expect("frame")
                        .closure
                        .upvalues
                        .get(slot)
                        .cloned()
                        .ok_or_else(|| runtime_error(span(), "wala ang upvalue"))?;
                    let value = self.peek_at(&chunk, offset)?.clone();
                    upvalue.borrow_mut().write(&mut self.stack, value);
                }
                OpCode::GetGlobal => {
                    let index = read_u16(&chunk, &mut ip) as usize;
                    let value =
                        self.globals
                            .get(global_base + index)
                            .cloned()
                            .ok_or_else(|| {
                                runtime_error(span(), format!("wala ang global na slot {index}"))
                            })?;
                    self.push(value);
                }
                OpCode::SetGlobal => {
                    let index = read_u16(&chunk, &mut ip) as usize;
                    let value = self.peek_at(&chunk, offset)?.clone();
                    let Some(target) = self.globals.get_mut(global_base + index) else {
                        return Err(runtime_error(
                            span(),
                            format!("wala ang global na slot {index}"),
                        ));
                    };
                    *target = value;
                }
                OpCode::Import => {
                    let id = read_u16(&chunk, &mut ip) as usize;
                    let value = self.import_module(id, &span())?;
                    self.push(value);
                }
                OpCode::ImportStd => {
                    let index = read_u16(&chunk, &mut ip);
                    let name = match chunk.constant(index) {
                        Some(Value::Str(name)) => name.to_string(),
                        _ => return Err(runtime_error(span(), "mali ang pangalan ng module")),
                    };
                    let value = self.stdlib.get(&name).cloned().ok_or_else(|| {
                        runtime_error(span(), format!("wala ang module na `{name}`"))
                    })?;
                    self.push(value);
                }

                OpCode::GetField => {
                    let index = read_u16(&chunk, &mut ip);
                    let name = match chunk.constant(index) {
                        Some(Value::Str(name)) => name.to_string(),
                        _ => return Err(runtime_error(span(), "mali ang pangalan ng field")),
                    };
                    let object = self.pop_at(&chunk, offset)?;
                    let field = match &object {
                        Value::Module(module) => module.get(&name).cloned(),
                        Value::Instance(instance) => instance.borrow().get(&name).cloned(),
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
                OpCode::SetField => {
                    let index = read_u16(&chunk, &mut ip);
                    let name = match chunk.constant(index) {
                        Some(Value::Str(name)) => name.to_string(),
                        _ => return Err(runtime_error(span(), "mali ang pangalan ng field")),
                    };
                    let value = self.pop_at(&chunk, offset)?;
                    let object = self.pop_at(&chunk, offset)?;
                    match &object {
                        Value::Instance(instance) => {
                            instance.borrow_mut().set(name, value.clone());
                        }
                        other => {
                            return Err(runtime_error(
                                span(),
                                format!("hindi pwedeng lagyan ng field ang {}", other.type_name()),
                            ));
                        }
                    }
                    self.push(value);
                }
                OpCode::Class => {
                    let name_index = read_u16(&chunk, &mut ip);
                    let class_name = match chunk.constant(name_index) {
                        Some(Value::Str(name)) => name.to_string(),
                        _ => return Err(runtime_error(span(), "mali ang pangalan ng klase")),
                    };
                    let count = read_byte(&chunk, &mut ip) as usize;
                    let mut names = Vec::with_capacity(count);
                    for _ in 0..count {
                        let index = read_u16(&chunk, &mut ip);
                        match chunk.constant(index) {
                            Some(Value::Str(name)) => names.push(name.to_string()),
                            _ => {
                                return Err(runtime_error(span(), "mali ang pangalan ng paraan"));
                            }
                        }
                    }

                    let mut methods = HashMap::with_capacity(count);
                    for name in names.into_iter().rev() {
                        let method = self.pop_at(&chunk, offset)?;
                        methods.insert(name, method);
                    }
                    self.push(Value::Class(Rc::new(Class::new(class_name, methods))));
                }

                OpCode::BuildList => {
                    let count = read_u16(&chunk, &mut ip) as usize;
                    let start = self
                        .stack
                        .len()
                        .checked_sub(count)
                        .ok_or_else(|| runtime_error(span(), "kulang ang laman ng stack"))?;
                    let items = self.stack.split_off(start);
                    self.push(Value::List(Rc::new(RefCell::new(List::new(items)))));
                }
                OpCode::ListInit => {
                    let size = self.pop_at(&chunk, offset)?;
                    let value = self.pop_at(&chunk, offset)?;
                    let Value::Int(size) = size else {
                        return Err(runtime_error(
                            span(),
                            "inaasahan ang numero bilang laki ng lista",
                        ));
                    };
                    if size < 0 {
                        return Err(runtime_error(span(), "negatibo ang laki ng lista"));
                    }
                    let items = vec![value; size as usize];
                    self.push(Value::List(Rc::new(RefCell::new(List::new(items)))));
                }
                OpCode::IndexGet => {
                    let index = self.pop_at(&chunk, offset)?;
                    let object = self.pop_at(&chunk, offset)?;
                    let value = match (&object, &index) {
                        (Value::List(list), Value::Int(index)) => {
                            let position = usize::try_from(*index)
                                .map_err(|_| runtime_error(span(), "negatibo ang index"))?;
                            let item = list.borrow().get(position).cloned();
                            item.ok_or_else(|| {
                                runtime_error(span(), format!("wala ang index {position} sa lista"))
                            })?
                        }
                        _ => {
                            return Err(runtime_error(
                                span(),
                                format!(
                                    "hindi pwedeng i-index ang {} gamit ang {}",
                                    object.type_name(),
                                    index.type_name()
                                ),
                            ));
                        }
                    };
                    self.push(value);
                }
                OpCode::IndexSet => {
                    let value = self.pop_at(&chunk, offset)?;
                    let index = self.pop_at(&chunk, offset)?;
                    let object = self.pop_at(&chunk, offset)?;
                    match (&object, &index) {
                        (Value::List(list), Value::Int(index)) => {
                            let position = usize::try_from(*index)
                                .map_err(|_| runtime_error(span(), "negatibo ang index"))?;
                            let replaced = list.borrow_mut().set(position, value.clone());
                            if replaced.is_none() {
                                return Err(runtime_error(
                                    span(),
                                    format!("wala ang index {position} sa lista"),
                                ));
                            }
                        }
                        _ => {
                            return Err(runtime_error(
                                span(),
                                format!(
                                    "hindi pwedeng lagyan ng index ang {} gamit ang {}",
                                    object.type_name(),
                                    index.type_name()
                                ),
                            ));
                        }
                    }
                    self.push(value);
                }
                OpCode::Invoke => {
                    let name_index = read_u16(&chunk, &mut ip);
                    let argc = read_byte(&chunk, &mut ip) as usize;
                    let name = match chunk.constant(name_index) {
                        Some(Value::Str(name)) => name.to_string(),
                        _ => return Err(runtime_error(span(), "mali ang pangalan ng method")),
                    };
                    let callee_index = self
                        .stack
                        .len()
                        .checked_sub(argc + 1)
                        .ok_or_else(|| runtime_error(span(), "kulang ang laman ng stack"))?;
                    let object = self.stack[callee_index].clone();
                    let args: Vec<Value> = self.stack[callee_index + 1..].to_vec();
                    self.stack.truncate(callee_index);
                    let result = self.invoke(object, &name, args, &span())?;
                    self.push(result);
                }
                OpCode::MakeRange => {
                    let inclusive = read_byte(&chunk, &mut ip) == 1;
                    let end = self.pop_at(&chunk, offset)?;
                    let start = self.pop_at(&chunk, offset)?;
                    let (Value::Int(start), Value::Int(end)) = (start, end) else {
                        return Err(runtime_error(span(), "inaasahan ang mga numero sa range"));
                    };
                    self.push(Value::Range(Rc::new(Range::new(start, end, inclusive))));
                }
                OpCode::IterInit => {
                    let value = self.pop_at(&chunk, offset)?;
                    let iterator = match value {
                        Value::Iterator(iterator) => iterator,
                        Value::List(list) => {
                            Rc::new(RefCell::new(TolIterator::from_list(&list.borrow())))
                        }
                        Value::Range(range) => {
                            Rc::new(RefCell::new(TolIterator::from_range((*range).clone())))
                        }
                        other => {
                            return Err(runtime_error(
                                span(),
                                format!("hindi maaaring isa-isahin ang {}", other.type_name()),
                            ));
                        }
                    };
                    self.push(Value::Iterator(iterator));
                }
                OpCode::IterNext => {
                    let target = read_u16(&chunk, &mut ip) as usize;
                    let iterator = match self.peek_at(&chunk, offset)? {
                        Value::Iterator(iterator) => iterator.clone(),
                        other => {
                            return Err(runtime_error(
                                span(),
                                format!("hindi iterator ang {}", other.type_name()),
                            ));
                        }
                    };
                    match iterator.borrow_mut().next() {
                        Some(value) => self.push(value),
                        None => ip = target,
                    }
                }

                OpCode::Add | OpCode::Sub | OpCode::Mul | OpCode::Div | OpCode::Mod => {
                    let right = self.pop_at(&chunk, offset)?;
                    let left = self.pop_at(&chunk, offset)?;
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
                    let value = self.pop_at(&chunk, offset)?;
                    self.push(
                        value
                            .negate()
                            .map_err(|error| runtime_error(span(), error.message))?,
                    );
                }
                OpCode::Not => {
                    let value = self.pop_at(&chunk, offset)?;
                    self.push(
                        value
                            .logical_not()
                            .map_err(|error| runtime_error(span(), error.message))?,
                    );
                }

                OpCode::Equal => {
                    let right = self.pop_at(&chunk, offset)?;
                    let left = self.pop_at(&chunk, offset)?;
                    self.push(Value::Bool(left.equals(&right)));
                }
                OpCode::NotEqual => {
                    let right = self.pop_at(&chunk, offset)?;
                    let left = self.pop_at(&chunk, offset)?;
                    self.push(Value::Bool(!left.equals(&right)));
                }
                OpCode::Greater | OpCode::GreaterEqual | OpCode::Less | OpCode::LessEqual => {
                    let right = self.pop_at(&chunk, offset)?;
                    let left = self.pop_at(&chunk, offset)?;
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
                    ip = read_u16(&chunk, &mut ip) as usize;
                }
                OpCode::JumpIfFalse => {
                    let target = read_u16(&chunk, &mut ip) as usize;
                    let value = self.pop_at(&chunk, offset)?;
                    let condition = value
                        .as_bool()
                        .map_err(|error| runtime_error(span(), error.message))?;
                    if !condition {
                        ip = target;
                    }
                }
                OpCode::JumpIfTrue => {
                    let target = read_u16(&chunk, &mut ip) as usize;
                    let value = self.pop_at(&chunk, offset)?;
                    let condition = value
                        .as_bool()
                        .map_err(|error| runtime_error(span(), error.message))?;
                    if condition {
                        ip = target;
                    }
                }

                OpCode::Call => {
                    let argc = read_byte(&chunk, &mut ip) as usize;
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
                        Value::Class(class) => {
                            let args: Vec<Value> = self.stack[callee_index + 1..].to_vec();
                            self.stack.truncate(callee_index);
                            let instance = Value::Instance(Rc::new(RefCell::new(Instance::new(
                                class.clone(),
                            ))));
                            if let Some(Value::Closure(constructor)) = class.method("bago").cloned()
                            {
                                self.call_closure(
                                    constructor,
                                    vec![instance.clone()],
                                    args,
                                    &span(),
                                )?;
                            } else if !args.is_empty() {
                                return Err(runtime_error(
                                    span(),
                                    format!(
                                        "ang `{}` ay walang `bago` na tumatanggap ng argumento",
                                        class.name
                                    ),
                                ));
                            }
                            self.push(instance);
                        }
                        Value::Closure(closure) => {
                            let function = &closure.function;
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
                            let next_chunk = closure.function.chunk.clone();
                            let next_module = closure.function.module_id;
                            self.frames.push(Frame {
                                closure,
                                ip: 0,
                                base: callee_index,
                                module_id: next_module,
                            });
                            ip = 0;
                            chunk = next_chunk;
                            base = callee_index;
                            global_base = self.global_bases.get(next_module).copied().unwrap_or(0);
                        }
                        other => {
                            return Err(runtime_error(
                                span(),
                                format!("hindi pwedeng tawagin ang {}", other.type_name()),
                            ));
                        }
                    }
                }
                OpCode::Closure => {
                    let index = read_u16(&chunk, &mut ip);
                    let function = match chunk.constant(index) {
                        Some(Value::Function(function)) => function.clone(),
                        _ => {
                            return Err(runtime_error(span(), "mali ang constant ng closure"));
                        }
                    };

                    let mut upvalues = Vec::with_capacity(function.upvalue_count);
                    for _ in 0..function.upvalue_count {
                        let is_local = read_byte(&chunk, &mut ip);
                        let index = read_byte(&chunk, &mut ip) as usize;
                        let upvalue = if is_local == 1 {
                            self.capture_upvalue(self.frame_base() + index)
                        } else {
                            self.frames
                                .last()
                                .expect("frame")
                                .closure
                                .upvalues
                                .get(index)
                                .cloned()
                                .ok_or_else(|| runtime_error(span(), "wala ang upvalue"))?
                        };
                        upvalues.push(upvalue);
                    }

                    self.push(Value::Closure(Rc::new(Closure::new(function, upvalues))));
                }
                OpCode::Return => {
                    let value = self.pop_at(&chunk, offset)?;
                    let frame = self.frames.pop().expect("frame");
                    self.close_upvalues(frame.base);
                    self.stack.truncate(frame.base);
                    self.push(value);

                    if self.frames.len() == stop_depth {
                        return Ok(Some(self.stack.pop().unwrap_or(Value::Null)));
                    }
                    let caller = self.frames.last().expect("frame");
                    ip = caller.ip;
                    chunk = caller.closure.function.chunk.clone();
                    base = caller.base;
                    global_base = self
                        .global_bases
                        .get(caller.module_id)
                        .copied()
                        .unwrap_or(0);
                }
            }
        }
    }

    #[inline(always)]
    fn push(&mut self, value: Value) {
        self.stack.push(value);
    }

    fn frame_base(&self) -> usize {
        self.frames.last().map_or(0, |frame| frame.base)
    }

    /// Run a module once and build the namespace object it exports.
    fn import_module(&mut self, id: usize, span: &Span) -> Result<Value, RuntimeError> {
        if let Some(value) = self.loaded.get(&id) {
            return Ok(value.clone());
        }

        let function = self
            .modules
            .get(id)
            .ok_or_else(|| runtime_error(span.clone(), "wala ang module"))?
            .function
            .clone();
        let closure = Rc::new(Closure::new(function, Vec::new()));
        let base = self.stack.len();
        self.frames.push(Frame {
            closure,
            ip: 0,
            base,
            module_id: id,
        });
        let depth = self.frames.len() - 1;
        self.run_until(depth)?;

        let base = self.global_bases.get(id).copied().unwrap_or(0);
        let (name, entries) = {
            let module = &self.modules[id];
            let entries = module
                .global_names
                .iter()
                .cloned()
                .zip(self.globals[base..].iter().cloned())
                .collect::<Vec<_>>();
            (module.name.clone(), entries)
        };

        let mut namespace = Module::new(name);
        for (name, value) in entries {
            if name != "std" {
                namespace.insert(name, value);
            }
        }

        let value = Value::Module(Rc::new(namespace));
        self.loaded.insert(id, value.clone());
        Ok(value)
    }

    fn capture_upvalue(&mut self, stack_index: usize) -> Rc<RefCell<Upvalue>> {
        if let Some((_, upvalue)) = self
            .open_upvalues
            .iter()
            .find(|(index, _)| *index == stack_index)
        {
            return upvalue.clone();
        }

        let upvalue = Rc::new(RefCell::new(Upvalue::new(stack_index)));
        self.open_upvalues.push((stack_index, upvalue.clone()));
        upvalue
    }

    /// Close every open upvalue that points at or above `from`.
    fn close_upvalues(&mut self, from: usize) {
        let stack = &self.stack;
        self.open_upvalues.retain(|(index, upvalue)| {
            if *index >= from {
                upvalue.borrow_mut().close(stack);
                false
            } else {
                true
            }
        });
    }

    /// Dispatch `object.name(args)` for modules, lists, and (later) instances
    /// and iterators.
    fn invoke(
        &mut self,
        object: Value,
        name: &str,
        args: Vec<Value>,
        span: &Span,
    ) -> Result<Value, RuntimeError> {
        match object {
            Value::Module(module) => {
                let field = module.get(name).cloned().ok_or_else(|| {
                    runtime_error(
                        span.clone(),
                        format!("wala ang `{name}` sa module na `{}`", module.name),
                    )
                })?;
                match field {
                    Value::NativeFunction(function) => function
                        .call(&args)
                        .map_err(|message| runtime_error(span.clone(), message)),
                    Value::Closure(closure) => self.call_closure(closure, Vec::new(), args, span),
                    other => Err(runtime_error(
                        span.clone(),
                        format!("hindi pwedeng tawagin ang {}", other.type_name()),
                    )),
                }
            }
            Value::List(list) => match name {
                "haba" => {
                    if !args.is_empty() {
                        return Err(runtime_error(span.clone(), "walang argumento ang `haba`"));
                    }
                    Ok(Value::Int(list.borrow().len() as i64))
                }
                "dagdag" => {
                    if args.len() != 1 {
                        return Err(runtime_error(
                            span.clone(),
                            "isa lang ang argumento ng `dagdag`",
                        ));
                    }
                    list.borrow_mut()
                        .push(args.into_iter().next().expect("one arg"));
                    Ok(Value::Null)
                }
                "iter" => {
                    if !args.is_empty() {
                        return Err(runtime_error(span.clone(), "walang argumento ang `iter`"));
                    }
                    Ok(Value::Iterator(Rc::new(RefCell::new(
                        TolIterator::from_list(&list.borrow()),
                    ))))
                }
                _ => Err(runtime_error(
                    span.clone(),
                    format!("wala ang method na `{name}` sa lista"),
                )),
            },
            Value::Range(range) => match name {
                "hakbang" => {
                    if args.len() != 1 {
                        return Err(runtime_error(
                            span.clone(),
                            "isa lang ang argumento ng `hakbang`",
                        ));
                    }
                    let Value::Int(step) = args[0] else {
                        return Err(runtime_error(
                            span.clone(),
                            "inaasahan ang numero sa `hakbang`",
                        ));
                    };
                    if step == 0 {
                        return Err(runtime_error(
                            span.clone(),
                            "hindi pwedeng sero ang hakbang",
                        ));
                    }
                    Ok(Value::Range(Rc::new((*range).clone().with_step(step))))
                }
                "iter" => {
                    if !args.is_empty() {
                        return Err(runtime_error(span.clone(), "walang argumento ang `iter`"));
                    }
                    Ok(Value::Iterator(Rc::new(RefCell::new(
                        TolIterator::from_range((*range).clone()),
                    ))))
                }
                _ => Err(runtime_error(
                    span.clone(),
                    format!("wala ang method na `{name}` sa sakop"),
                )),
            },
            Value::Iterator(iterator) => match name {
                "iMap" => {
                    if args.len() != 1 {
                        return Err(runtime_error(
                            span.clone(),
                            "isa lang ang argumento ng `iMap`",
                        ));
                    }
                    let function = args.into_iter().next().expect("one arg");
                    let mut mapped = Vec::new();
                    loop {
                        let next = iterator.borrow_mut().next();
                        let Some(value) = next else { break };
                        mapped.push(self.call_value(function.clone(), vec![value], span)?);
                    }
                    Ok(Value::Iterator(Rc::new(RefCell::new(
                        TolIterator::from_items(mapped),
                    ))))
                }
                "ipuninSaLista" => {
                    if !args.is_empty() {
                        return Err(runtime_error(
                            span.clone(),
                            "walang argumento ang `ipuninSaLista`",
                        ));
                    }
                    let mut items = Vec::new();
                    while let Some(value) = iterator.borrow_mut().next() {
                        items.push(value);
                    }
                    Ok(Value::List(Rc::new(RefCell::new(List::new(items)))))
                }
                _ => Err(runtime_error(
                    span.clone(),
                    format!("wala ang method na `{name}` sa iterator"),
                )),
            },
            Value::Instance(instance) => {
                // An instance field shadows a class method, and calling it does
                // not bind `sarili` (it was not defined as a method).
                let field = instance.borrow().get(name).cloned();
                if let Some(field) = field {
                    return self.call_value(field, args, span);
                }

                let class = instance.borrow().class.clone();
                let method = class.method(name).cloned().ok_or_else(|| {
                    runtime_error(
                        span.clone(),
                        format!("wala ang method na `{name}` sa `{}`", class.name),
                    )
                })?;
                match method {
                    Value::Closure(closure) => self.call_closure(
                        closure,
                        vec![Value::Instance(instance.clone())],
                        args,
                        span,
                    ),
                    Value::NativeFunction(function) => function
                        .call(&args)
                        .map_err(|message| runtime_error(span.clone(), message)),
                    other => Err(runtime_error(
                        span.clone(),
                        format!("hindi pwedeng tawagin ang {}", other.type_name()),
                    )),
                }
            }
            Value::Str(text) => match name {
                "bilangNumero" => {
                    if !args.is_empty() {
                        return Err(runtime_error(
                            span.clone(),
                            "walang argumento ang `bilangNumero`",
                        ));
                    }
                    if let Ok(value) = text.parse::<i64>() {
                        Ok(Value::Int(value))
                    } else if let Ok(value) = text.parse::<f64>() {
                        Ok(Value::Float(value))
                    } else {
                        Err(runtime_error(
                            span.clone(),
                            format!("hindi numero ang `{text}`"),
                        ))
                    }
                }
                _ => Err(runtime_error(
                    span.clone(),
                    format!("wala ang method na `{name}` sa teksto"),
                )),
            },
            other => Err(runtime_error(
                span.clone(),
                format!(
                    "hindi pwedeng tawagin ang `{name}` sa {}",
                    other.type_name()
                ),
            )),
        }
    }

    /// Call any callable value, running a Tol closure to completion if needed.
    fn call_value(
        &mut self,
        callee: Value,
        args: Vec<Value>,
        span: &Span,
    ) -> Result<Value, RuntimeError> {
        match callee {
            Value::NativeFunction(function) => function
                .call(&args)
                .map_err(|message| runtime_error(span.clone(), message)),
            Value::Closure(closure) => self.call_closure(closure, Vec::new(), args, span),
            other => Err(runtime_error(
                span.clone(),
                format!("hindi pwedeng tawagin ang {}", other.type_name()),
            )),
        }
    }

    /// Call a closure with optional leading slots (such as `sarili`).
    fn call_closure(
        &mut self,
        closure: Rc<Closure>,
        leading: Vec<Value>,
        args: Vec<Value>,
        span: &Span,
    ) -> Result<Value, RuntimeError> {
        if args.len() != closure.function.arity {
            return Err(runtime_error(
                span.clone(),
                format!(
                    "ang `{}` ay tumatanggap ng {} na argumento, nakuha ang {}",
                    closure.function.name,
                    closure.function.arity,
                    args.len()
                ),
            ));
        }
        if self.frames.len() >= MAX_FRAMES {
            return Err(runtime_error(span.clone(), "sobrang lalim ng tawag"));
        }

        let base = self.stack.len();
        self.stack.push(Value::Closure(closure.clone()));
        self.stack.extend(leading);
        self.stack.extend(args);
        let module_id = closure.function.module_id;
        self.frames.push(Frame {
            closure,
            ip: 0,
            base,
            module_id,
        });

        let depth = self.frames.len() - 1;
        let value = self.run_until(depth)?;
        Ok(value.unwrap_or(Value::Null))
    }

    #[inline(always)]
    fn pop_at(&mut self, chunk: &Chunk, offset: usize) -> Result<Value, RuntimeError> {
        self.stack
            .pop()
            .ok_or_else(|| runtime_error(chunk.span_at(offset), "kulang ang laman ng stack"))
    }

    #[inline(always)]
    fn peek_at(&self, chunk: &Chunk, offset: usize) -> Result<&Value, RuntimeError> {
        self.stack
            .last()
            .ok_or_else(|| runtime_error(chunk.span_at(offset), "kulang ang laman ng stack"))
    }
}

fn runtime_error(span: Span, message: impl Into<String>) -> RuntimeError {
    RuntimeError {
        message: message.into(),
        span,
    }
}

#[inline]
fn read_byte(chunk: &Chunk, ip: &mut usize) -> u8 {
    let byte = chunk.code()[*ip];
    *ip += 1;
    byte
}

#[inline]
fn read_u16(chunk: &Chunk, ip: &mut usize) -> u16 {
    let high = read_byte(chunk, ip) as u16;
    let low = read_byte(chunk, ip) as u16;
    (high << 8) | low
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(chunk: &Chunk) -> Result<VmResult, RuntimeError> {
        let function = Rc::new(Function::new("script", 0, 0, 0, chunk.clone()));
        let module = ModuleRuntime {
            name: "test".into(),
            function,
            global_names: Vec::new(),
        };
        Vm::new(vec![module], Vec::new(), HashMap::new()).run(0)
    }

    #[test]
    fn adds_numbers() {
        let mut chunk = Chunk::default();
        chunk.write(OpCode::Constant, 0..1);
        let one = chunk.add_constant(Value::Int(1)).expect("constant");
        chunk.write_u16(one, 0..1);
        chunk.write(OpCode::Constant, 2..3);
        let two = chunk.add_constant(Value::Int(2)).expect("constant");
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
        let text = chunk.add_constant(Value::str("a")).expect("constant");
        chunk.write_u16(text, 5..10);
        chunk.write(OpCode::Constant, 11..13);
        let one = chunk.add_constant(Value::Int(1)).expect("constant");
        chunk.write_u16(one, 11..13);
        chunk.write(OpCode::Sub, 14..20);
        chunk.write(OpCode::Return, 14..20);

        let error = run(&chunk).unwrap_err();
        assert_eq!(error.span, 14..20);
        assert!(error.message.contains("`-`"));
    }
}
