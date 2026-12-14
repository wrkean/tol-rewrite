//! Semantic analysis: scopes, name resolution, and the case-collision rule.
//!
//! The analyzer only validates. It does not rewrite the AST or assign frame
//! slots; code generation does that. Its job is to report, in Tagalog:
//!
//! - names that are not defined,
//! - declarations repeated in the same scope,
//! - two in-scope names that differ only by case,
//! - `sarili` used outside a method.

use std::collections::HashMap;

use crate::diagnostics::{Diagnostic, Span};
use crate::parser::ast::{Block, Expr, ExprKind, Function, Program, Stmt, StmtKind};

/// Names that are always in scope: the standard library modules.
///
/// They are fallbacks, not declarations, so a user may shadow one.
pub const PRELUDE: &[&str] = &["io", "file", "oras", "sistema", "math", "teksto"];

/// The result of analyzing a program.
#[derive(Debug, Default)]
pub struct Analysis {
    pub diagnostics: Vec<Diagnostic>,
    /// User-declared top-level names, in declaration order.
    pub globals: Vec<String>,
}

/// Analyze a parsed program.
pub fn analyze(program: &Program) -> Analysis {
    Analyzer::new().analyze(program)
}

#[derive(Debug, Clone)]
struct Decl {
    span: Span,
}

struct Analyzer {
    scopes: Vec<HashMap<String, Decl>>,
    diagnostics: Vec<Diagnostic>,
    globals: Vec<String>,
    in_method: bool,
}

impl Analyzer {
    fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
            diagnostics: Vec::new(),
            globals: Vec::new(),
            in_method: false,
        }
    }

    fn analyze(mut self, program: &Program) -> Analysis {
        for stmt in &program.statements {
            self.statement(stmt);
        }

        Analysis {
            diagnostics: self.diagnostics,
            globals: self.globals,
        }
    }

    // ---- scopes ----

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn at_global_scope(&self) -> bool {
        self.scopes.len() == 1
    }

    fn declare(&mut self, name: &str, span: Span) {
        let current = self.scopes.last().expect("there is always a scope");

        if let Some(existing) = current.get(name) {
            self.diagnostics.push(
                Diagnostic::error(format!("muling idineklara ang `{name}`"))
                    .with_label(span, "bagong deklarasyon")
                    .with_label(existing.span.clone(), "unang deklarasyon"),
            );
            return;
        }

        if let Some((existing_name, existing)) = case_match(current, name) {
            let existing_name = existing_name.to_string();
            let existing_span = existing.span.clone();
            self.diagnostics.push(
                Diagnostic::error(format!(
                    "magkaiba lamang sa malaki/maliit na titik ang `{name}` at `{existing_name}`"
                ))
                .with_label(span, "bagong deklarasyon")
                .with_label(existing_span, "may katulad na pangalan")
                .with_help("hindi pwedeng magkaiba lamang sa case ang dalawang pangalan"),
            );
            return;
        }

        // A shadowing declaration must not differ from an outer name by case
        // only: both would still be visible from this scope.
        let outer = self.scopes.iter().rev().skip(1).find_map(|scope| {
            case_match(scope, name).map(|(n, d)| (n.to_string(), d.span.clone()))
        });

        if let Some((outer_name, outer_span)) = outer
            && outer_name != name
        {
            self.diagnostics.push(
                Diagnostic::error(format!(
                    "magkaiba lamang sa malaki/maliit na titik ang `{name}` at `{outer_name}`"
                ))
                .with_label(span.clone(), "bagong deklarasyon")
                .with_label(outer_span, "may katulad na pangalan sa labas")
                .with_help("hindi pwedeng magkaiba lamang sa case ang dalawang pangalan"),
            );
        }

        // Prelude names may be shadowed, but not by a name that differs only
        // by case.
        if let Some(prelude) = PRELUDE
            .iter()
            .find(|prelude| prelude.eq_ignore_ascii_case(name) && **prelude != name)
        {
            self.diagnostics.push(
                Diagnostic::error(format!(
                    "magkaiba lamang sa malaki/maliit na titik ang `{name}` at `{prelude}`"
                ))
                .with_label(span.clone(), "bagong deklarasyon")
                .with_help("hindi pwedeng magkaiba lamang sa case ang dalawang pangalan"),
            );
        }

        self.scopes
            .last_mut()
            .expect("there is always a scope")
            .insert(name.to_string(), Decl { span });
    }

    fn resolve(&mut self, name: &str, span: Span) {
        if self
            .scopes
            .iter()
            .rev()
            .any(|scope| scope.contains_key(name))
        {
            return;
        }

        if PRELUDE.contains(&name) {
            return;
        }

        let suggestion = self
            .scopes
            .iter()
            .rev()
            .find_map(|scope| case_match(scope, name).map(|(n, _)| n.to_string()))
            .or_else(|| {
                PRELUDE
                    .iter()
                    .find(|prelude| prelude.eq_ignore_ascii_case(name))
                    .map(|prelude| (*prelude).to_string())
            });

        let mut diagnostic = Diagnostic::error(format!("hindi kilala ang pangalan na `{name}`"))
            .with_label(span, "hindi ito nahanap");
        if let Some(suggestion) = suggestion {
            diagnostic = diagnostic.with_help(format!(
                "may `{suggestion}` na pangalan; case-sensitive ang Tol"
            ));
        }
        self.diagnostics.push(diagnostic);
    }

    // ---- statements ----

    fn statement(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let {
                name,
                name_span,
                value,
            } => {
                self.expr(value);
                self.declare(name, name_span.clone());
                if self.at_global_scope() {
                    self.globals.push(name.clone());
                }
            }
            StmtKind::Function(function) => {
                self.declare(&function.name, function.name_span.clone());
                if self.at_global_scope() {
                    self.globals.push(function.name.clone());
                }
                self.function(function, false);
            }
            StmtKind::Class {
                name,
                name_span,
                methods,
            } => {
                self.declare(name, name_span.clone());
                if self.at_global_scope() {
                    self.globals.push(name.clone());
                }
                self.method_table(methods);
                for method in methods {
                    self.function(method, true);
                }
            }
            StmtKind::If {
                condition,
                then_branch,
                elifs,
                else_branch,
            } => {
                self.expr(condition);
                self.block(then_branch);
                for (condition, block) in elifs {
                    self.expr(condition);
                    self.block(block);
                }
                if let Some(block) = else_branch {
                    self.block(block);
                }
            }
            StmtKind::While { condition, body } => {
                self.expr(condition);
                self.block(body);
            }
            StmtKind::ForEach {
                binding,
                binding_span,
                iterable,
                body,
            } => {
                self.expr(iterable);
                self.push_scope();
                self.declare(binding, binding_span.clone());
                self.block(body);
                self.pop_scope();
            }
            StmtKind::Return { value } => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
            StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Import { segments } => {
                if let Some(name) = segments.last() {
                    self.declare(name, stmt.span.clone());
                    if self.at_global_scope() {
                        self.globals.push(name.clone());
                    }
                }
            }
            StmtKind::Expr(expr) => self.expr(expr),
        }
    }

    fn block(&mut self, block: &Block) {
        self.push_scope();
        for stmt in &block.statements {
            self.statement(stmt);
        }
        self.pop_scope();
    }

    fn function(&mut self, function: &Function, is_method: bool) {
        let saved = self.in_method;
        self.in_method = is_method;

        self.push_scope();
        for param in &function.params {
            self.declare(&param.name, param.span.clone());
        }
        self.block(&function.body);
        self.pop_scope();

        self.in_method = saved;
    }

    fn method_table(&mut self, methods: &[Function]) {
        let mut seen: HashMap<String, Span> = HashMap::new();
        for method in methods {
            if let Some(existing) = seen.get(&method.name) {
                self.diagnostics.push(
                    Diagnostic::error(format!("muling idineklara ang paraang `{}`", method.name))
                        .with_label(method.name_span.clone(), "bagong deklarasyon")
                        .with_label(existing.clone(), "unang deklarasyon"),
                );
                continue;
            }

            if let Some((existing_name, existing_span)) = case_match_spans(&seen, &method.name) {
                self.diagnostics.push(
                    Diagnostic::error(format!(
                        "magkaiba lamang sa malaki/maliit na titik ang `{}` at `{existing_name}`",
                        method.name
                    ))
                    .with_label(method.name_span.clone(), "bagong deklarasyon")
                    .with_label(existing_span, "may katulad na pangalan"),
                );
                continue;
            }

            seen.insert(method.name.clone(), method.name_span.clone());
        }
    }

    // ---- expressions ----

    fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Str(_) => {}
            ExprKind::Identifier(name) => self.resolve(name, expr.span.clone()),
            ExprKind::SelfValue => {
                if !self.in_method {
                    self.diagnostics.push(
                        Diagnostic::error("wala ang `sarili` sa labas ng paraan")
                            .with_label(expr.span.clone(), "hindi ito may bisa dito")
                            .with_help("gamitin lamang ang `sarili` sa loob ng paraan ng `klase`"),
                    );
                }
            }
            ExprKind::Unary { operand, .. } => self.expr(operand),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
                if !matches!(
                    target.kind,
                    ExprKind::Identifier(_) | ExprKind::Field { .. } | ExprKind::Index { .. }
                ) {
                    self.diagnostics.push(
                        Diagnostic::error("hindi pwedeng lagyan ng halaga ang expression na ito")
                            .with_label(target.span.clone(), "hindi ito maaaring paglagyan"),
                    );
                }
            }
            ExprKind::Call { callee, args } => {
                self.expr(callee);
                for arg in args {
                    self.expr(arg);
                }
            }
            ExprKind::Field { object, .. } => self.expr(object),
            ExprKind::Index { object, index } => {
                self.expr(object);
                self.expr(index);
            }
            ExprKind::Range { start, end, .. } => {
                self.expr(start);
                self.expr(end);
            }
            ExprKind::Lambda { params, body } => {
                self.push_scope();
                for param in params {
                    self.declare(&param.name, param.span.clone());
                }
                self.expr(body);
                self.pop_scope();
            }
            ExprKind::List(elements) => {
                for element in elements {
                    self.expr(element);
                }
            }
            ExprKind::ListInit { value, size } => {
                self.expr(value);
                self.expr(size);
            }
        }
    }
}

fn case_match<'a>(scope: &'a HashMap<String, Decl>, name: &str) -> Option<(&'a str, &'a Decl)> {
    scope
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(key, decl)| (key.as_str(), decl))
}

fn case_match_spans<'a>(scope: &'a HashMap<String, Span>, name: &str) -> Option<(&'a str, Span)> {
    scope
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(key, span)| (key.as_str(), span.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analyze_source(source: &str) -> Analysis {
        let lexed = crate::lexer::lex(source);
        assert!(lexed.diagnostics.is_empty(), "{:?}", lexed.diagnostics);
        let parsed = crate::parser::parse(lexed.tokens);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        analyze(&parsed.program)
    }

    fn assert_clean(source: &str) {
        let analysis = analyze_source(source);
        assert!(
            analysis.diagnostics.is_empty(),
            "{:?}",
            analysis.diagnostics
        );
    }

    fn assert_has(source: &str, needle: &str) {
        let analysis = analyze_source(source);
        assert!(
            analysis.diagnostics.iter().any(|diagnostic| {
                diagnostic.message.contains(needle)
                    || diagnostic
                        .help
                        .as_deref()
                        .is_some_and(|help| help.contains(needle))
            }),
            "expected `{needle}` in {:?}",
            analysis.diagnostics
        );
    }

    #[test]
    fn resolves_shadowing_and_block_scopes() {
        assert_clean("ang x = 1\nkung totoo:\n    ang x = 2\n    x\nx");
    }

    #[test]
    fn resolves_function_params_and_recursion() {
        assert_clean(
            "paraan fib(n):\n    kung n < 2:\n        ibalik n\n    ibalik fib(n - 1) + fib(n - 2)",
        );
    }

    #[test]
    fn allows_shadowing_prelude_names() {
        assert_clean("ang teksto = 1\nang x = teksto");
    }

    #[test]
    fn rejects_case_only_prelude_collision() {
        assert_has("ang Teksto = 1", "malaki/maliit");
    }

    #[test]
    fn reports_case_only_collision_in_one_scope() {
        assert_has("ang Teksto = 1\nang teksto = 2", "malaki/maliit");
    }

    #[test]
    fn reports_case_only_shadowing_across_scopes() {
        assert_has("ang X = 1\nparaan f():\n    ang x = 2", "malaki/maliit");
    }

    #[test]
    fn allows_same_case_shadowing() {
        assert_clean("ang x = 1\nparaan f():\n    ang x = 2\n    x");
    }

    #[test]
    fn reports_duplicate_declaration() {
        assert_has("ang x = 1\nang x = 2", "muling idineklara");
    }

    #[test]
    fn reports_duplicate_param() {
        assert_has("paraan f(x, x):\n    ibalik x", "muling idineklara");
    }

    #[test]
    fn reports_undefined_name() {
        assert_has("x = 1", "hindi kilala");
    }

    #[test]
    fn suggests_the_right_case() {
        assert_has("ang x = 1\ny = 2", "hindi kilala");
        assert_has("ang x = 1\nX = 2", "case-sensitive");
    }

    #[test]
    fn block_local_is_not_visible_after_the_block() {
        assert_has("kung totoo:\n    ang y = 1\ny", "hindi kilala");
    }

    #[test]
    fn reports_sarili_outside_method() {
        assert_has("ang x = sarili", "sarili");
    }

    #[test]
    fn allows_sarili_inside_method() {
        assert_clean(
            "klase Tao:\n    paraan bago(p):\n        sarili.p = p\n    paraan get():\n        ibalik sarili.p",
        );
    }

    #[test]
    fn reports_duplicate_and_case_colliding_methods() {
        assert_has(
            "klase Tao:\n    paraan f():\n        ibalik 1\n    paraan f():\n        ibalik 2",
            "muling idineklara",
        );
        assert_has(
            "klase Tao:\n    paraan F():\n        ibalik 1\n    paraan f():\n        ibalik 2",
            "malaki/maliit",
        );
    }

    #[test]
    fn collects_globals() {
        let analysis = analyze_source(
            "ang x = 1\nparaan f():\n    ibalik x\nklase K:\n    paraan bago():\n        ang y = 1",
        );
        assert_eq!(analysis.globals, vec!["x", "f", "K"]);
    }

    #[test]
    fn verifies_assignable_targets() {
        assert_has("1 = 2", "hindi pwedeng lagyan ng halaga");
    }
}
