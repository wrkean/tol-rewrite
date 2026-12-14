//! Bytecode generation.

use std::collections::HashMap;
use std::rc::Rc;

use crate::diagnostics::{Diagnostic, Span};
use crate::parser::ast::{
    AssignOp, BinaryOp, Block, Expr, ExprKind, Function as AstFunction, Program, Stmt, StmtKind,
    UnaryOp,
};
use crate::vm::{chunk::Chunk, function::Function as VmFunction, opcode::OpCode, value::Value};

/// The result of compiling a program.
#[derive(Debug, Default)]
pub struct CompileOutput {
    pub chunk: Chunk,
    pub diagnostics: Vec<Diagnostic>,
}

/// Compile a program. `globals` is the ordered list of global names; the index
/// of a name in this list is the global slot used by the bytecode.
pub fn compile(program: &Program, globals: &[String]) -> CompileOutput {
    Compiler::new(globals).compile(program)
}

struct Local {
    name: String,
    depth: usize,
}

struct LoopContext {
    continue_target: usize,
    breaks: Vec<usize>,
}

struct Compiler {
    chunk: Chunk,
    globals: HashMap<String, u16>,
    locals: Vec<Local>,
    scope_depth: usize,
    loops: Vec<LoopContext>,
    diagnostics: Vec<Diagnostic>,
}

impl Compiler {
    fn new(globals: &[String]) -> Self {
        let globals = globals
            .iter()
            .enumerate()
            .map(|(index, name)| (name.clone(), index as u16))
            .collect();

        Self {
            chunk: Chunk::default(),
            globals,
            locals: Vec::new(),
            scope_depth: 0,
            loops: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn compile(mut self, program: &Program) -> CompileOutput {
        for stmt in &program.statements {
            self.statement(stmt);
        }

        let span = program
            .statements
            .last()
            .map_or(0..0, |stmt| stmt.span.clone());
        self.emit(OpCode::Null, span.clone());
        self.emit(OpCode::Return, span);

        CompileOutput {
            chunk: self.chunk,
            diagnostics: self.diagnostics,
        }
    }

    // ---- emitting ----

    fn emit(&mut self, op: OpCode, span: Span) {
        self.chunk.write(op, span);
    }

    fn emit_byte(&mut self, byte: u8, span: Span) {
        self.chunk.write_byte(byte, span);
    }

    fn emit_u16(&mut self, value: u16, span: Span) {
        self.chunk.write_u16(value, span);
    }

    fn emit_constant(&mut self, value: Value, span: Span) {
        let index = self.chunk.add_constant(value);
        self.emit(OpCode::Constant, span.clone());
        self.emit_u16(index, span);
    }

    /// Emit a jump with a placeholder target and return the operand offset.
    fn emit_jump(&mut self, op: OpCode, span: Span) -> usize {
        self.emit(op, span.clone());
        self.emit_byte(0xff, span.clone());
        self.emit_byte(0xff, span);
        self.chunk.len() - 2
    }

    fn patch_jump(&mut self, offset: usize) {
        let target = u16::try_from(self.chunk.len()).expect("chunk too large");
        self.chunk.patch_u16(offset, target);
    }

    fn emit_loop(&mut self, target: usize, span: Span) {
        self.emit(OpCode::Jump, span.clone());
        let target = u16::try_from(target).expect("chunk too large");
        self.emit_u16(target, span);
    }

    // ---- scopes ----

    fn begin_scope(&mut self) {
        self.scope_depth += 1;
    }

    fn end_scope(&mut self, span: Span) {
        self.scope_depth -= 1;
        while self
            .locals
            .last()
            .is_some_and(|local| local.depth > self.scope_depth)
        {
            self.emit(OpCode::Pop, span.clone());
            self.locals.pop();
        }
    }

    fn declare_local(&mut self, name: &str) {
        self.locals.push(Local {
            name: name.to_string(),
            depth: self.scope_depth,
        });
    }

    fn resolve_local(&self, name: &str) -> Option<u8> {
        self.locals
            .iter()
            .rposition(|local| local.name == name)
            .and_then(|index| u8::try_from(index).ok())
    }

    fn resolve_global(&self, name: &str) -> Option<u16> {
        self.globals.get(name).copied()
    }

    fn load_name(&mut self, name: &str, span: Span) {
        if let Some(slot) = self.resolve_local(name) {
            self.emit(OpCode::GetLocal, span.clone());
            self.emit_byte(slot, span);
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
                if self.scope_depth == 0 {
                    if let Some(index) = self.resolve_global(name) {
                        self.emit(OpCode::SetGlobal, stmt.span.clone());
                        self.emit_u16(index, stmt.span.clone());
                        self.emit(OpCode::Pop, stmt.span.clone());
                    } else {
                        self.diagnostics.push(
                            Diagnostic::error(format!("hindi kilala ang pangalan na `{name}`"))
                                .with_label(stmt.span.clone(), "hindi ito nahanap"),
                        );
                    }
                } else {
                    self.declare_local(name);
                }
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
                let loop_start = self.chunk.len();
                self.expression(condition);
                let exit_jump = self.emit_jump(OpCode::JumpIfFalse, condition.span.clone());

                self.loops.push(LoopContext {
                    continue_target: loop_start,
                    breaks: Vec::new(),
                });
                self.begin_scope();
                self.block(body);
                self.end_scope(body.span.clone());
                let context = self.loops.pop().expect("loop context");

                self.emit_loop(loop_start, stmt.span.clone());
                self.patch_jump(exit_jump);
                for jump in context.breaks {
                    self.patch_jump(jump);
                }
            }
            StmtKind::Break => {
                if self.loops.is_empty() {
                    self.diagnostics.push(
                        Diagnostic::error("ang `biyakin` ay dapat nasa loob ng loop")
                            .with_label(stmt.span.clone(), "wala itong malalabasan"),
                    );
                    return;
                }
                let jump = self.emit_jump(OpCode::Jump, stmt.span.clone());
                self.loops
                    .last_mut()
                    .expect("loop context")
                    .breaks
                    .push(jump);
            }
            StmtKind::Continue => {
                let Some(target) = self.loops.last().map(|context| context.continue_target) else {
                    self.diagnostics.push(
                        Diagnostic::error("ang `ituloy` ay dapat nasa loob ng loop")
                            .with_label(stmt.span.clone(), "wala itong babalikan"),
                    );
                    return;
                };
                self.emit_loop(target, stmt.span.clone());
            }
            StmtKind::Return { value } => {
                match value {
                    Some(value) => self.expression(value),
                    None => self.emit(OpCode::Null, stmt.span.clone()),
                }
                self.emit(OpCode::Return, stmt.span.clone());
            }
            StmtKind::Function(function) => {
                let compiled = self.compile_function(function);
                let index = self.chunk.add_constant(Value::Function(compiled));
                self.emit(OpCode::Constant, stmt.span.clone());
                self.emit_u16(index, stmt.span.clone());

                if self.scope_depth == 0 {
                    if let Some(global) = self.resolve_global(&function.name) {
                        self.emit(OpCode::SetGlobal, stmt.span.clone());
                        self.emit_u16(global, stmt.span.clone());
                        self.emit(OpCode::Pop, stmt.span.clone());
                    }
                } else {
                    self.declare_local(&function.name);
                }
            }
            StmtKind::Class { .. } => {
                self.unsupported(stmt.span.clone(), "ang `klase`");
            }
            StmtKind::ForEach { .. } => {
                self.unsupported(stmt.span.clone(), "ang `bawat`");
            }
            StmtKind::Import { .. } => {
                self.unsupported(stmt.span.clone(), "ang `kunin`");
            }
        }
    }

    fn block(&mut self, block: &Block) {
        for stmt in &block.statements {
            self.statement(stmt);
        }
    }

    /// Compile a function body into its own chunk.
    fn compile_function(&mut self, function: &AstFunction) -> Rc<VmFunction> {
        let mut compiler = self.nested();

        // Slot 0 is the callee itself.
        compiler.locals.push(Local {
            name: String::new(),
            depth: 0,
        });
        for param in &function.params {
            compiler.declare_local(&param.name);
        }

        compiler.begin_scope();
        compiler.block(&function.body);
        compiler.end_scope(function.body.span.clone());
        compiler.emit(OpCode::Null, function.span.clone());
        compiler.emit(OpCode::Return, function.span.clone());

        self.diagnostics.append(&mut compiler.diagnostics);
        Rc::new(VmFunction::new(
            function.name.clone(),
            function.params.len(),
            compiler.chunk,
        ))
    }

    fn nested(&self) -> Self {
        Self {
            chunk: Chunk::default(),
            globals: self.globals.clone(),
            locals: Vec::new(),
            scope_depth: 0,
            loops: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    // ---- expressions ----

    fn expression(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Int(value) => self.emit_constant(Value::Int(*value), expr.span.clone()),
            ExprKind::Float(value) => self.emit_constant(Value::Float(*value), expr.span.clone()),
            ExprKind::Str(value) => {
                self.emit_constant(Value::str(value), expr.span.clone());
            }
            ExprKind::Bool(true) => self.emit(OpCode::True, expr.span.clone()),
            ExprKind::Bool(false) => self.emit(OpCode::False, expr.span.clone()),
            ExprKind::Identifier(name) => self.load_name(name, expr.span.clone()),
            ExprKind::SelfValue => self.unsupported(expr.span.clone(), "ang `sarili`"),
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
                let index = self.chunk.add_constant(Value::str(name));
                self.emit(OpCode::GetField, expr.span.clone());
                self.emit_u16(index, expr.span.clone());
            }
            ExprKind::Index { .. } => self.unsupported(expr.span.clone(), "ang index access"),
            ExprKind::Range { .. } => self.unsupported(expr.span.clone(), "ang range"),
            ExprKind::Lambda { .. } => self.unsupported(expr.span.clone(), "ang lambda"),
            ExprKind::List(_) => self.unsupported(expr.span.clone(), "ang lista"),
            ExprKind::ListInit { .. } => {
                self.unsupported(expr.span.clone(), "ang list initialization")
            }
        }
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
        let ExprKind::Identifier(name) = &target.kind else {
            self.unsupported(
                target.span.clone(),
                "ang paglalagay ng halaga sa field o index",
            );
            return;
        };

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
}
