//! Bytecode generation.

use std::{collections::HashMap, rc::Rc};

use crate::diagnostics::{Diagnostic, Span};
use crate::parser::ast::{
    AssignOp, BinaryOp, Block, Expr, ExprKind, Function as AstFunction, Param, Program, Stmt,
    StmtKind, UnaryOp,
};
use crate::vm::{chunk::Chunk, function::Function as VmFunction, opcode::OpCode, value::Value};

/// The result of compiling a program.
#[derive(Debug, Default)]
pub struct CompileOutput {
    pub chunk: Chunk,
    pub diagnostics: Vec<Diagnostic>,
}

/// What an import statement refers to.
#[derive(Debug, Clone)]
pub enum ImportTarget {
    /// A user module, by id.
    Module(usize),
    /// A standard library module, by name.
    Stdlib(String),
}

/// Compile a program. `globals` is the ordered list of global names; the index
/// of a name in this list is the global slot used by the bytecode. `imports`
/// maps an import path (segments joined with `/`) to its target.
pub fn compile(
    program: &Program,
    globals: &[String],
    imports: &HashMap<String, ImportTarget>,
    module_id: usize,
) -> CompileOutput {
    Compiler::new(globals, imports, module_id).compile(program, false)
}

/// Compile one REPL input. If the last statement is an expression, its value is
/// returned instead of discarded.
pub fn compile_repl(
    program: &Program,
    globals: &[String],
    imports: &HashMap<String, ImportTarget>,
    module_id: usize,
) -> CompileOutput {
    Compiler::new(globals, imports, module_id).compile(program, true)
}

struct Local {
    name: String,
    depth: usize,
    captured: bool,
}

/// Where a captured upvalue comes from, in the enclosing function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UpvalueSource {
    Local(u8),
    Upvalue(u8),
}

struct LoopContext {
    continue_target: usize,
    breaks: Vec<usize>,
    cleanup_depth: usize,
}

/// The state of one function being compiled. The compiler keeps a stack of
/// these; the last one is the function currently being written.
struct FunctionContext {
    chunk: Chunk,
    locals: Vec<Local>,
    scope_depth: usize,
    upvalues: Vec<UpvalueSource>,
    loops: Vec<LoopContext>,
}

impl FunctionContext {
    fn new(is_script: bool) -> Self {
        let locals = if is_script {
            Vec::new()
        } else {
            vec![Local {
                name: String::new(),
                depth: 0,
                captured: false,
            }]
        };

        Self {
            chunk: Chunk::default(),
            locals,
            scope_depth: 0,
            upvalues: Vec::new(),
            loops: Vec::new(),
        }
    }
}

struct Compiler {
    functions: Vec<FunctionContext>,
    globals: HashMap<String, u16>,
    imports: HashMap<String, ImportTarget>,
    module_id: usize,
    diagnostics: Vec<Diagnostic>,
}

impl Compiler {
    fn new(globals: &[String], imports: &HashMap<String, ImportTarget>, module_id: usize) -> Self {
        let globals = globals
            .iter()
            .enumerate()
            .map(|(index, name)| (name.clone(), index as u16))
            .collect();

        Self {
            functions: vec![FunctionContext::new(true)],
            globals,
            imports: imports.clone(),
            module_id,
            diagnostics: Vec::new(),
        }
    }

    fn compile(mut self, program: &Program, echo_last: bool) -> CompileOutput {
        let statements = &program.statements;
        let echo_index = if echo_last {
            statements
                .len()
                .checked_sub(1)
                .filter(|&index| matches!(&statements[index].kind, StmtKind::Expr(_)))
        } else {
            None
        };

        let end = echo_index.unwrap_or(statements.len());
        for stmt in &statements[..end] {
            self.statement(stmt);
        }

        if let Some(index) = echo_index {
            let StmtKind::Expr(expr) = &statements[index].kind else {
                unreachable!("echo index is an expression");
            };
            self.expression(expr);
            self.emit(OpCode::Return, expr.span.clone());
        } else {
            let span = statements.last().map_or(0..0, |stmt| stmt.span.clone());
            self.emit(OpCode::Null, span.clone());
            self.emit(OpCode::Return, span);
        }

        let context = self.functions.pop().expect("script context");
        CompileOutput {
            chunk: context.chunk,
            diagnostics: self.diagnostics,
        }
    }

    // ---- emitting ----

    fn current(&self) -> &FunctionContext {
        self.functions.last().expect("function context")
    }

    fn current_mut(&mut self) -> &mut FunctionContext {
        self.functions.last_mut().expect("function context")
    }

    fn emit(&mut self, op: OpCode, span: Span) {
        self.current_mut().chunk.write(op, span);
    }

    fn emit_byte(&mut self, byte: u8, span: Span) {
        self.current_mut().chunk.write_byte(byte, span);
    }

    fn emit_u16(&mut self, value: u16, span: Span) {
        self.current_mut().chunk.write_u16(value, span);
    }

    /// Emit a jump with a placeholder target and return the operand offset.
    fn emit_jump(&mut self, op: OpCode, span: Span) -> usize {
        self.emit(op, span.clone());
        self.emit_byte(0xff, span.clone());
        self.emit_byte(0xff, span);
        self.current().chunk.len() - 2
    }

    fn patch_jump(&mut self, offset: usize) {
        match u16::try_from(self.current().chunk.len()) {
            Ok(target) => self.current_mut().chunk.patch_u16(offset, target),
            Err(_) => self.diagnostics.push(
                Diagnostic::error("sobrang haba ng isang bahagi ng programa")
                    .with_help("hatiin ang code sa mas maliliit na paraan"),
            ),
        }
    }

    fn emit_loop(&mut self, target: usize, span: Span) {
        let target = match u16::try_from(target) {
            Ok(target) => target,
            Err(_) => {
                self.diagnostics.push(
                    Diagnostic::error("sobrang haba ng isang bahagi ng programa")
                        .with_help("hatiin ang code sa mas maliliit na paraan"),
                );
                u16::MAX
            }
        };
        self.emit(OpCode::Jump, span.clone());
        self.emit_u16(target, span);
    }

    fn emit_closure(&mut self, function: Rc<VmFunction>, upvalues: &[UpvalueSource], span: Span) {
        let index = self.constant_index(Value::Function(function), span.clone());
        self.emit(OpCode::Closure, span.clone());
        self.emit_u16(index, span.clone());
        for source in upvalues {
            let (is_local, index) = match source {
                UpvalueSource::Local(index) => (1u8, *index),
                UpvalueSource::Upvalue(index) => (0u8, *index),
            };
            self.emit_byte(is_local, span.clone());
            self.emit_byte(index, span.clone());
        }
    }

    // ---- scopes ----

    fn scope_depth(&self) -> usize {
        self.current().scope_depth
    }

    fn begin_scope(&mut self) {
        self.current_mut().scope_depth += 1;
    }

    fn end_scope(&mut self, span: Span) {
        let context = self.current_mut();
        context.scope_depth -= 1;

        while context
            .locals
            .last()
            .is_some_and(|local| local.depth > context.scope_depth)
        {
            let local = context.locals.pop().expect("local");
            let op = if local.captured {
                OpCode::CloseUpvalue
            } else {
                OpCode::Pop
            };
            context.chunk.write(op, span.clone());
        }
    }

    fn emit_cleanup(&mut self, depth: usize, span: Span) {
        let ops: Vec<OpCode> = self
            .current()
            .locals
            .iter()
            .rev()
            .take_while(|local| local.depth > depth)
            .map(|local| {
                if local.captured {
                    OpCode::CloseUpvalue
                } else {
                    OpCode::Pop
                }
            })
            .collect();

        for op in ops {
            self.emit(op, span.clone());
        }
    }

    fn declare_local(&mut self, name: &str) {
        let depth = self.current().scope_depth;
        self.current_mut().locals.push(Local {
            name: name.to_string(),
            depth,
            captured: false,
        });
    }

    fn resolve_local(&self, name: &str) -> Option<u8> {
        self.current()
            .locals
            .iter()
            .rposition(|local| local.name == name)
            .and_then(|index| u8::try_from(index).ok())
    }

    fn resolve_global(&self, name: &str) -> Option<u16> {
        self.globals.get(name).copied()
    }

    /// Resolve a name captured from an enclosing function, adding upvalue
    /// descriptors at every level on the way out.
    fn resolve_upvalue(&mut self, name: &str) -> Option<u8> {
        self.resolve_upvalue_at(self.functions.len() - 1, name)
    }

    fn resolve_upvalue_at(&mut self, function_index: usize, name: &str) -> Option<u8> {
        if function_index == 0 {
            return None;
        }
        let parent = function_index - 1;

        let local_slot = self.functions[parent]
            .locals
            .iter()
            .rposition(|local| local.name == name)
            .and_then(|index| u8::try_from(index).ok());

        if let Some(slot) = local_slot {
            self.functions[parent].locals[slot as usize].captured = true;
            return Some(self.add_upvalue(function_index, UpvalueSource::Local(slot)));
        }

        let upvalue = self.resolve_upvalue_at(parent, name)?;
        Some(self.add_upvalue(function_index, UpvalueSource::Upvalue(upvalue)))
    }

    fn add_upvalue(&mut self, function_index: usize, source: UpvalueSource) -> u8 {
        let upvalues = &mut self.functions[function_index].upvalues;
        if let Some(index) = upvalues.iter().position(|existing| *existing == source) {
            return index as u8;
        }
        upvalues.push(source);
        (upvalues.len() - 1) as u8
    }

    fn load_name(&mut self, name: &str, span: Span) {
        if let Some(slot) = self.resolve_local(name) {
            self.emit(OpCode::GetLocal, span.clone());
            self.emit_byte(slot, span);
        } else if let Some(index) = self.resolve_upvalue(name) {
            self.emit(OpCode::GetUpvalue, span.clone());
            self.emit_byte(index, span);
        } else if let Some(index) = self.resolve_global(name) {
            self.emit(OpCode::GetGlobal, span.clone());
            self.emit_u16(index, span);
        } else {
            self.diagnostics.push(
                Diagnostic::error(format!("hindi kilala ang pangalan na `{name}`"))
                    .with_label(span, "hindi ito nahanap"),
            );
        }
    }

    fn store_name(&mut self, name: &str, span: Span) {
        if let Some(slot) = self.resolve_local(name) {
            self.emit(OpCode::SetLocal, span.clone());
            self.emit_byte(slot, span);
        } else if let Some(index) = self.resolve_upvalue(name) {
            self.emit(OpCode::SetUpvalue, span.clone());
            self.emit_byte(index, span);
        } else if let Some(index) = self.resolve_global(name) {
            self.emit(OpCode::SetGlobal, span.clone());
            self.emit_u16(index, span);
        } else {
            self.diagnostics.push(
                Diagnostic::error(format!("hindi kilala ang pangalan na `{name}`"))
                    .with_label(span, "hindi ito nahanap"),
            );
        }
    }

    fn unsupported(&mut self, span: Span, what: &str) {
        self.diagnostics.push(
            Diagnostic::error(format!("hindi pa sinusuportahan: {what}"))
                .with_label(span.clone(), "hindi pa ito nagagawa sa ngayon"),
        );
        self.emit(OpCode::Null, span);
    }

    // ---- statements ----

    fn statement(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { name, value, .. } => {
                self.expression(value);
                self.bind(name, stmt.span.clone());
            }
            StmtKind::Function(function) => {
                let (compiled, upvalues) = self.compile_function(function);
                self.emit_closure(compiled, &upvalues, stmt.span.clone());
                self.bind(&function.name, stmt.span.clone());
            }
            StmtKind::Expr(expr) => {
                self.expression(expr);
                self.emit(OpCode::Pop, expr.span.clone());
            }
            StmtKind::If {
                condition,
                then_branch,
                elifs,
                else_branch,
            } => {
                self.expression(condition);
                let mut else_jump = self.emit_jump(OpCode::JumpIfFalse, condition.span.clone());

                self.begin_scope();
                self.block(then_branch);
                self.end_scope(then_branch.span.clone());

                let mut end_jumps = Vec::new();
                for (condition, block) in elifs {
                    end_jumps.push(self.emit_jump(OpCode::Jump, condition.span.clone()));
                    self.patch_jump(else_jump);
                    self.expression(condition);
                    else_jump = self.emit_jump(OpCode::JumpIfFalse, condition.span.clone());
                    self.begin_scope();
                    self.block(block);
                    self.end_scope(block.span.clone());
                }

                if let Some(block) = else_branch {
                    end_jumps.push(self.emit_jump(OpCode::Jump, block.span.clone()));
                    self.patch_jump(else_jump);
                    self.begin_scope();
                    self.block(block);
                    self.end_scope(block.span.clone());
                } else {
                    self.patch_jump(else_jump);
                }

                for jump in end_jumps {
                    self.patch_jump(jump);
                }
            }
            StmtKind::While { condition, body } => {
                let loop_start = self.current().chunk.len();
                self.expression(condition);
                let exit_jump = self.emit_jump(OpCode::JumpIfFalse, condition.span.clone());

                let cleanup_depth = self.scope_depth();
                self.current_mut().loops.push(LoopContext {
                    continue_target: loop_start,
                    breaks: Vec::new(),
                    cleanup_depth,
                });
                self.begin_scope();
                self.block(body);
                self.end_scope(body.span.clone());
                let context = self.current_mut().loops.pop().expect("loop context");

                self.emit_loop(loop_start, stmt.span.clone());
                self.patch_jump(exit_jump);
                for jump in context.breaks {
                    self.patch_jump(jump);
                }
            }
            StmtKind::Break => {
                let Some(depth) = self.current().loops.last().map(|loop_| loop_.cleanup_depth)
                else {
                    self.diagnostics.push(
                        Diagnostic::error("ang `biyakin` ay dapat nasa loob ng loop")
                            .with_label(stmt.span.clone(), "wala itong malalabasan"),
                    );
                    return;
                };
                self.emit_cleanup(depth, stmt.span.clone());
                let jump = self.emit_jump(OpCode::Jump, stmt.span.clone());
                self.current_mut()
                    .loops
                    .last_mut()
                    .expect("loop")
                    .breaks
                    .push(jump);
            }
            StmtKind::Continue => {
                let Some((target, depth)) = self
                    .current()
                    .loops
                    .last()
                    .map(|loop_| (loop_.continue_target, loop_.cleanup_depth))
                else {
                    self.diagnostics.push(
                        Diagnostic::error("ang `ituloy` ay dapat nasa loob ng loop")
                            .with_label(stmt.span.clone(), "wala itong babalikan"),
                    );
                    return;
                };
                self.emit_cleanup(depth, stmt.span.clone());
                self.emit_loop(target, stmt.span.clone());
            }
            StmtKind::Return { value } => {
                match value {
                    Some(value) => self.expression(value),
                    None => self.emit(OpCode::Null, stmt.span.clone()),
                }
                self.emit(OpCode::Return, stmt.span.clone());
            }
            StmtKind::Class { name, methods, .. } => {
                if methods.len() > u8::MAX as usize {
                    self.diagnostics.push(
                        Diagnostic::error("sobrang dami ng paraan sa klase")
                            .with_label(stmt.span.clone(), "hindi kaya ang ganito kadami"),
                    );
                    return;
                }

                for method in methods {
                    let (compiled, upvalues) = self.compile_method(method);
                    self.emit_closure(compiled, &upvalues, method.span.clone());
                }

                let name_index = self.constant_index(Value::str(name), stmt.span.clone());
                self.emit(OpCode::Class, stmt.span.clone());
                self.emit_u16(name_index, stmt.span.clone());
                self.emit_byte(methods.len() as u8, stmt.span.clone());
                for method in methods {
                    let index = self.constant_index(Value::str(&method.name), stmt.span.clone());
                    self.emit_u16(index, stmt.span.clone());
                }

                self.bind(name, stmt.span.clone());
            }
            StmtKind::ForEach {
                binding,
                iterable,
                body,
                ..
            } => {
                self.begin_scope();
                self.expression(iterable);
                self.emit(OpCode::IterInit, stmt.span.clone());
                self.declare_local("<iterator>");

                let loop_start = self.current().chunk.len();
                let exit_jump = self.emit_jump(OpCode::IterNext, stmt.span.clone());
                let cleanup_depth = self.scope_depth();
                self.current_mut().loops.push(LoopContext {
                    continue_target: loop_start,
                    breaks: Vec::new(),
                    cleanup_depth,
                });

                self.begin_scope();
                self.declare_local(binding);
                self.block(body);
                self.end_scope(body.span.clone());

                let context = self.current_mut().loops.pop().expect("loop context");
                self.emit_loop(loop_start, stmt.span.clone());
                self.patch_jump(exit_jump);
                for jump in context.breaks {
                    self.patch_jump(jump);
                }
                self.end_scope(stmt.span.clone());
            }
            StmtKind::Import { segments } => {
                let key = segments.join("/");
                let Some(target) = self.imports.get(&key).cloned() else {
                    self.diagnostics.push(
                        Diagnostic::error(format!("hindi mahanap ang module na `{key}`"))
                            .with_label(stmt.span.clone(), "hindi ito nahanap"),
                    );
                    return;
                };

                match target {
                    ImportTarget::Module(module) => {
                        self.emit(OpCode::Import, stmt.span.clone());
                        self.emit_u16(module as u16, stmt.span.clone());
                    }
                    ImportTarget::Stdlib(name) => {
                        let index = self.constant_index(Value::str(&name), stmt.span.clone());
                        self.emit(OpCode::ImportStd, stmt.span.clone());
                        self.emit_u16(index, stmt.span.clone());
                    }
                }

                let name = segments.last().expect("non-empty import path");
                if let Some(index) = self.resolve_global(name) {
                    self.emit(OpCode::SetGlobal, stmt.span.clone());
                    self.emit_u16(index, stmt.span.clone());
                    self.emit(OpCode::Pop, stmt.span.clone());
                }
            }
        }
    }

    /// Store the value on top of the stack as a global (at top level) or as a
    /// new local.
    fn bind(&mut self, name: &str, span: Span) {
        if self.scope_depth() == 0 {
            if let Some(index) = self.resolve_global(name) {
                self.emit(OpCode::SetGlobal, span.clone());
                self.emit_u16(index, span.clone());
                self.emit(OpCode::Pop, span);
            }
        } else {
            self.declare_local(name);
        }
    }

    fn block(&mut self, block: &Block) {
        for stmt in &block.statements {
            self.statement(stmt);
        }
    }

    /// Compile a named function body into its own chunk.
    fn compile_function(&mut self, function: &AstFunction) -> (Rc<VmFunction>, Vec<UpvalueSource>) {
        self.functions.push(FunctionContext::new(false));

        for param in &function.params {
            self.declare_local(&param.name);
        }
        self.begin_scope();
        self.block(&function.body);
        self.end_scope(function.body.span.clone());
        self.emit(OpCode::Null, function.span.clone());
        self.emit(OpCode::Return, function.span.clone());

        let context = self.functions.pop().expect("function context");
        (
            Rc::new(VmFunction::new(
                function.name.clone(),
                function.params.len(),
                context.upvalues.len(),
                self.module_id,
                context.chunk,
            )),
            context.upvalues,
        )
    }

    /// Compile a method body. Slot 1 is `sarili`; parameters follow.
    fn compile_method(&mut self, method: &AstFunction) -> (Rc<VmFunction>, Vec<UpvalueSource>) {
        self.functions.push(FunctionContext::new(false));

        self.declare_local("sarili");
        for param in &method.params {
            self.declare_local(&param.name);
        }
        self.begin_scope();
        self.block(&method.body);
        self.end_scope(method.body.span.clone());
        self.emit(OpCode::Null, method.span.clone());
        self.emit(OpCode::Return, method.span.clone());

        let context = self.functions.pop().expect("function context");
        (
            Rc::new(VmFunction::new(
                method.name.clone(),
                method.params.len(),
                context.upvalues.len(),
                self.module_id,
                context.chunk,
            )),
            context.upvalues,
        )
    }

    // ---- expressions ----

    fn expression(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Int(value) => self.emit_constant(Value::Int(*value), expr.span.clone()),
            ExprKind::Float(value) => self.emit_constant(Value::Float(*value), expr.span.clone()),
            ExprKind::Str(value) => self.emit_constant(Value::str(value), expr.span.clone()),
            ExprKind::Bool(true) => self.emit(OpCode::True, expr.span.clone()),
            ExprKind::Bool(false) => self.emit(OpCode::False, expr.span.clone()),
            ExprKind::Identifier(name) => self.load_name(name, expr.span.clone()),
            ExprKind::SelfValue => self.load_name("sarili", expr.span.clone()),
            ExprKind::Unary { op, operand } => {
                self.expression(operand);
                let opcode = match op {
                    UnaryOp::Neg => OpCode::Neg,
                    UnaryOp::Not => OpCode::Not,
                };
                self.emit(opcode, expr.span.clone());
            }
            ExprKind::Binary { op, left, right } => {
                self.binary(*op, left, right, expr.span.clone());
            }
            ExprKind::Assign { target, op, value } => {
                self.assign(target, *op, value, expr.span.clone());
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Field { object, name } = &callee.kind {
                    self.expression(object);
                    for arg in args {
                        self.expression(arg);
                    }
                    if let Ok(argc) = u8::try_from(args.len()) {
                        let index = self.constant_index(Value::str(name), expr.span.clone());
                        self.emit(OpCode::Invoke, expr.span.clone());
                        self.emit_u16(index, expr.span.clone());
                        self.emit_byte(argc, expr.span.clone());
                    } else {
                        self.diagnostics
                            .push(Diagnostic::error("sobra ang argumento").with_label(
                                expr.span.clone(),
                                "hindi kaya ang ganito karaming argumento",
                            ));
                    }
                    return;
                }

                self.expression(callee);
                for arg in args {
                    self.expression(arg);
                }
                if let Ok(argc) = u8::try_from(args.len()) {
                    self.emit(OpCode::Call, expr.span.clone());
                    self.emit_byte(argc, expr.span.clone());
                } else {
                    self.diagnostics
                        .push(Diagnostic::error("sobra ang argumento").with_label(
                            expr.span.clone(),
                            "hindi kaya ang ganito karaming argumento",
                        ));
                }
            }
            ExprKind::Field { object, name } => {
                self.expression(object);
                let index = self.constant_index(Value::str(name), expr.span.clone());
                self.emit(OpCode::GetField, expr.span.clone());
                self.emit_u16(index, expr.span.clone());
            }
            ExprKind::Lambda { params, body } => {
                self.compile_lambda(params, body, expr.span.clone());
            }
            ExprKind::Index { object, index } => {
                self.expression(object);
                self.expression(index);
                self.emit(OpCode::IndexGet, expr.span.clone());
            }
            ExprKind::List(elements) => {
                for element in elements {
                    self.expression(element);
                }
                if let Ok(count) = u16::try_from(elements.len()) {
                    self.emit(OpCode::BuildList, expr.span.clone());
                    self.emit_u16(count, expr.span.clone());
                } else {
                    self.diagnostics.push(
                        Diagnostic::error("sobrang haba ng lista")
                            .with_label(expr.span.clone(), "hindi kaya ang ganito kahaba"),
                    );
                }
            }
            ExprKind::ListInit { value, size } => {
                self.expression(value);
                self.expression(size);
                self.emit(OpCode::ListInit, expr.span.clone());
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                self.expression(start);
                self.expression(end);
                self.emit(OpCode::MakeRange, expr.span.clone());
                self.emit_byte(u8::from(*inclusive), expr.span.clone());
            }
        }
    }

    fn constant_index(&mut self, value: Value, span: Span) -> u16 {
        match self.current_mut().chunk.add_constant(value) {
            Some(index) => index,
            None => {
                self.diagnostics.push(
                    Diagnostic::error("sobra ang constant sa isang bahagi ng programa")
                        .with_label(span, "hindi na kaya ng bytecode"),
                );
                0
            }
        }
    }

    fn emit_constant(&mut self, value: Value, span: Span) {
        let index = self.constant_index(value, span.clone());
        self.emit(OpCode::Constant, span.clone());
        self.emit_u16(index, span);
    }

    /// Compile an anonymous function. Its body is an expression.
    fn compile_lambda(&mut self, params: &[Param], body: &Expr, span: Span) {
        self.functions.push(FunctionContext::new(false));

        for param in params {
            self.declare_local(&param.name);
        }
        self.expression(body);
        self.emit(OpCode::Return, span.clone());

        let context = self.functions.pop().expect("function context");
        let function = Rc::new(VmFunction::new(
            "<lambda>",
            params.len(),
            context.upvalues.len(),
            self.module_id,
            context.chunk,
        ));
        self.emit_closure(function, &context.upvalues, span);
    }

    fn binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr, span: Span) {
        match op {
            BinaryOp::And => {
                self.expression(left);
                let false_jump = self.emit_jump(OpCode::JumpIfFalse, span.clone());
                self.expression(right);
                let end_jump = self.emit_jump(OpCode::Jump, span.clone());
                self.patch_jump(false_jump);
                self.emit(OpCode::False, span.clone());
                self.patch_jump(end_jump);
            }
            BinaryOp::Or => {
                self.expression(left);
                let true_jump = self.emit_jump(OpCode::JumpIfTrue, span.clone());
                self.expression(right);
                let end_jump = self.emit_jump(OpCode::Jump, span.clone());
                self.patch_jump(true_jump);
                self.emit(OpCode::True, span.clone());
                self.patch_jump(end_jump);
            }
            _ => {
                self.expression(left);
                self.expression(right);
                let opcode = match op {
                    BinaryOp::Add => OpCode::Add,
                    BinaryOp::Sub => OpCode::Sub,
                    BinaryOp::Mul => OpCode::Mul,
                    BinaryOp::Div => OpCode::Div,
                    BinaryOp::Mod => OpCode::Mod,
                    BinaryOp::Eq => OpCode::Equal,
                    BinaryOp::Ne => OpCode::NotEqual,
                    BinaryOp::Lt => OpCode::Less,
                    BinaryOp::Le => OpCode::LessEqual,
                    BinaryOp::Gt => OpCode::Greater,
                    BinaryOp::Ge => OpCode::GreaterEqual,
                    BinaryOp::And | BinaryOp::Or => unreachable!("handled above"),
                };
                self.emit(opcode, span);
            }
        }
    }

    fn assign(&mut self, target: &Expr, op: AssignOp, value: &Expr, span: Span) {
        match &target.kind {
            ExprKind::Identifier(name) => {
                if op != AssignOp::Assign {
                    self.load_name(name, target.span.clone());
                }
                self.expression(value);
                if op != AssignOp::Assign {
                    let opcode = match op {
                        AssignOp::Add => OpCode::Add,
                        AssignOp::Sub => OpCode::Sub,
                        AssignOp::Mul => OpCode::Mul,
                        AssignOp::Div => OpCode::Div,
                        AssignOp::Mod => OpCode::Mod,
                        AssignOp::Assign => unreachable!("handled above"),
                    };
                    self.emit(opcode, span);
                }
                self.store_name(name, target.span.clone());
            }
            ExprKind::Index { object, index } if op == AssignOp::Assign => {
                self.expression(object);
                self.expression(index);
                self.expression(value);
                self.emit(OpCode::IndexSet, span);
            }
            ExprKind::Field { object, name } if op == AssignOp::Assign => {
                self.expression(object);
                self.expression(value);
                let index = self.constant_index(Value::str(name), span.clone());
                self.emit(OpCode::SetField, span.clone());
                self.emit_u16(index, span);
            }
            _ => self.unsupported(
                target.span.clone(),
                "ang paglalagay ng halaga sa field o index",
            ),
        }
    }
}
