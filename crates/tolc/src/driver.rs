//! Orchestrates loading, compiling, and running a program.

use crate::{
    analyzer::{self, Analysis},
    builtins, codegen,
    diagnostics::Diagnostic,
    lexer, parser,
    vm::{Vm, VmResult, value::Value},
};

/// The result of running a source file.
#[derive(Debug, Default)]
pub struct RunResult {
    pub diagnostics: Vec<Diagnostic>,
    pub execution: Option<VmResult>,
}

/// Lex, parse, analyze, compile, and run a source string.
///
/// Stops at the first stage that produces diagnostics.
pub fn run_source(source: &str) -> RunResult {
    let lexed = lexer::lex(source);
    if !lexed.diagnostics.is_empty() {
        return RunResult {
            diagnostics: lexed.diagnostics,
            execution: None,
        };
    }

    let parsed = parser::parse(lexed.tokens);
    if !parsed.diagnostics.is_empty() {
        return RunResult {
            diagnostics: parsed.diagnostics,
            execution: None,
        };
    }

    let analysis = analyzer::analyze(&parsed.program);
    if !analysis.diagnostics.is_empty() {
        return RunResult {
            diagnostics: analysis.diagnostics,
            execution: None,
        };
    }

    let globals = global_names(&analysis);
    let compiled = codegen::compile(&parsed.program, &globals);
    if !compiled.diagnostics.is_empty() {
        return RunResult {
            diagnostics: compiled.diagnostics,
            execution: None,
        };
    }

    let vm_globals = initial_globals(&globals);
    match Vm::new(vm_globals).run(compiled.chunk) {
        Ok(execution) => RunResult {
            diagnostics: Vec::new(),
            execution: Some(execution),
        },
        Err(error) => RunResult {
            diagnostics: vec![
                Diagnostic::error(error.message).with_label(error.span, "dito nangyari"),
            ],
            execution: None,
        },
    }
}

/// The global slot names, in slot order: prelude names first, then user
/// declarations.
fn global_names(analysis: &Analysis) -> Vec<String> {
    let mut names: Vec<String> = analyzer::PRELUDE
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    names.extend(analysis.globals.iter().cloned());
    names
}

/// The initial value of each global slot.
fn initial_globals(names: &[String]) -> Vec<Value> {
    names
        .iter()
        .map(|name| match name.as_str() {
            "std" => builtins::std_module(),
            "Lista" => builtins::list_module(),
            _ => Value::Null,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(source: &str) -> VmResult {
        let result = run_source(source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        result.execution.expect("execution")
    }

    fn first_user_global(execution: &VmResult) -> &Value {
        &execution.globals[analyzer::PRELUDE.len()]
    }

    #[test]
    fn evaluates_arithmetic_into_a_global() {
        let execution = run("ang x = 1 + 2 * 3");
        assert_eq!(first_user_global(&execution), &Value::Int(7));
    }

    #[test]
    fn evaluates_if_else() {
        let execution = run("ang x = 0\nkung mali:\n    x = 1\nkungwala:\n    x = 2");
        assert_eq!(first_user_global(&execution), &Value::Int(2));
    }

    #[test]
    fn evaluates_else_if() {
        let execution =
            run("ang x = 0\nkung mali:\n    x = 1\nkundi totoo:\n    x = 2\nkungwala:\n    x = 3");
        assert_eq!(first_user_global(&execution), &Value::Int(2));
    }

    #[test]
    fn evaluates_while_loop() {
        let execution = run("ang x = 0\nhabang x < 3:\n    x += 1");
        assert_eq!(first_user_global(&execution), &Value::Int(3));
    }

    #[test]
    fn evaluates_break() {
        let execution =
            run("ang x = 0\nhabang totoo:\n    x += 1\n    kung x == 2:\n        biyakin");
        assert_eq!(first_user_global(&execution), &Value::Int(2));
    }

    #[test]
    fn evaluates_continue() {
        let execution = run(
            "ang x = 0\nang y = 0\nhabang x < 5:\n    x += 1\n    kung x == 3:\n        ituloy\n    y += 1",
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Int(4)
        );
    }

    #[test]
    fn short_circuits_and_or() {
        let execution = run("ang x = mali at (1 / 0)\nang y = totoo o (1 / 0)");
        assert_eq!(first_user_global(&execution), &Value::Bool(false));
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Bool(true)
        );
    }

    #[test]
    fn reads_block_locals() {
        let execution = run("ang x = 0\nkung totoo:\n    ang y = 5\n    x = y");
        assert_eq!(first_user_global(&execution), &Value::Int(5));
    }

    #[test]
    fn reports_runtime_type_errors() {
        let result = run_source("ang x = \"a\" - 1");
        assert_eq!(result.diagnostics.len(), 1);
        assert!(result.diagnostics[0].message.contains("`-`"));
        assert!(!result.diagnostics[0].labels.is_empty());
    }

    #[test]
    fn resolves_std_modules() {
        let execution = run("ang x = std.io");
        assert!(matches!(first_user_global(&execution), Value::Module(_)));
    }

    #[test]
    fn calls_native_functions() {
        let result = run_source("std.io.isulatln()");
        assert_eq!(result.diagnostics.len(), 1);
        assert!(
            result.diagnostics[0].message.contains("hindi bababa sa 1"),
            "{:?}",
            result.diagnostics
        );
    }

    #[test]
    fn calls_functions_and_returns_values() {
        let execution = run(
            "paraan fib(n):\n    kung n < 2:\n        ibalik n\n    ibalik fib(n - 1) + fib(n - 2)\nang x = fib(10)",
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Int(55)
        );
    }

    #[test]
    fn functions_return_null_by_default() {
        let execution = run("paraan f():\n    ang x = 1\nang y = f()");
        assert_eq!(execution.globals[analyzer::PRELUDE.len() + 1], Value::Null);
    }

    #[test]
    fn reports_arity_mismatch() {
        let result = run_source("paraan f(a):\n    ibalik a\nf()");
        assert_eq!(result.diagnostics.len(), 1);
        assert!(
            result.diagnostics[0].message.contains("tumatanggap"),
            "{:?}",
            result.diagnostics
        );
    }

    #[test]
    fn evaluates_lambdas() {
        let execution = run("ang f = |x| x * 2\nang y = f(5)");
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Int(10)
        );
    }

    #[test]
    fn closures_capture_mutable_upvalues() {
        let execution = run(
            "paraan counter():\n    ang n = 0\n    ibalik |x| n += x\nang c = counter()\nc(1)\nc(2)\nang x = c(0)",
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 2],
            Value::Int(3)
        );
    }

    #[test]
    fn builds_and_indexes_lists() {
        let execution = run("ang xs = [1, 2, 3]\nang y = xs[1]");
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Int(2)
        );
    }

    #[test]
    fn mutates_lists_through_aliases() {
        let execution = run("ang xs = [1]\nang ys = xs\nys.dagdag(2)\nang n = xs.haba()");
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 2],
            Value::Int(2)
        );
    }

    #[test]
    fn creates_lists_with_lista_bago() {
        let execution = run("ang xs = Lista.bago()\nxs.dagdag(1)\nang n = xs.haba()");
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Int(1)
        );
    }

    #[test]
    fn assigns_list_indexes() {
        let execution = run("ang xs = [1, 2]\nxs[0] = 9\nang y = xs[0]");
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Int(9)
        );
    }

    #[test]
    fn reports_out_of_bounds_indexes() {
        let result = run_source("ang xs = [1]\nxs[5]");
        assert_eq!(result.diagnostics.len(), 1);
        assert!(result.diagnostics[0].message.contains("index"));
    }

    #[test]
    fn iterates_ranges() {
        let execution = run("ang total = 0\nbawat n sa 0..=5:\n    total += n");
        assert_eq!(first_user_global(&execution), &Value::Int(15));
    }

    #[test]
    fn iterates_ranges_with_step() {
        let execution = run("ang total = 0\nbawat n sa (0..=6).hakbang(2):\n    total += n");
        assert_eq!(first_user_global(&execution), &Value::Int(12));
    }

    #[test]
    fn maps_and_collects_iterators() {
        let execution = run(
            "ang xs = [1, 2, 3]\nang ys = xs.iter().iMap(|x| x * 2).ipuninSaLista()\nang n = ys[2]",
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 2],
            Value::Int(6)
        );
    }

    #[test]
    fn continue_unwinds_loop_locals() {
        let execution = run(
            "ang total = 0\nbawat n sa 0..5:\n    ang doble = n * 2\n    kung n == 2:\n        ituloy\n    total += doble",
        );
        assert_eq!(first_user_global(&execution), &Value::Int(16));
        assert!(execution.stack.is_empty(), "{:?}", execution.stack);
    }

    #[test]
    fn break_unwinds_loop_locals() {
        let execution = run(
            "ang total = 0\nbawat n sa 0..10:\n    ang doble = n * 2\n    kung n == 3:\n        biyakin\n    total += doble",
        );
        assert_eq!(first_user_global(&execution), &Value::Int(6));
        assert!(execution.stack.is_empty(), "{:?}", execution.stack);
    }

    #[test]
    fn creates_instances_with_constructors() {
        let execution = run(
            "klase Tao:\n    paraan bago(pangalan):\n        sarili.pangalan = pangalan\n    paraan bati():\n        ibalik \"Kumusta, \" + sarili.pangalan\nang bata = Tao(\"Juan\")\nang x = bata.bati()",
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 2],
            Value::str("Kumusta, Juan")
        );
    }

    #[test]
    fn instances_keep_their_own_fields() {
        let execution = run(
            "klase Bilang:\n    paraan bago(n):\n        sarili.n = n\nang a = Bilang(1)\nang b = Bilang(2)\nang x = a.n + b.n",
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 3],
            Value::Int(3)
        );
    }

    #[test]
    fn classes_without_bago_take_no_arguments() {
        let execution = run("klase WalangLaman\nang bagay = WalangLaman()\nang x = bagay");
        assert!(matches!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Instance(_)
        ));
    }

    #[test]
    fn reports_missing_methods() {
        let result = run_source("klase WalangLaman\nang bagay = WalangLaman()\nbagay.wala()");
        assert_eq!(result.diagnostics.len(), 1);
        assert!(result.diagnostics[0].message.contains("wala"));
    }

    #[test]
    fn reports_undefined_names_before_running() {
        let result = run_source("x = 1");
        assert!(result.diagnostics[0].message.contains("hindi kilala"));
        assert!(result.execution.is_none());
    }
}
