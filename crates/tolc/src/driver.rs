//! Orchestrates loading, compiling, and running a program.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

use crate::{
    analyzer::{self, Analysis},
    builtins,
    codegen::{self, ImportTarget},
    diagnostics::Diagnostic,
    lexer,
    parser::{
        self,
        ast::{Program, StmtKind},
    },
    vm::{ModuleRuntime, Vm, VmResult, function::Function, value::Value},
};

/// A source file that participated in a run.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub name: String,
    pub source: String,
}

/// The result of running a source file.
#[derive(Debug, Default)]
pub struct RunResult {
    pub diagnostics: Vec<Diagnostic>,
    pub execution: Option<VmResult>,
    /// Every file that was read, for rendering diagnostics.
    pub sources: Vec<SourceFile>,
}

/// One loaded module, before compilation.
struct LoadedModule {
    id: usize,
    name: String,
    program: Program,
    imports: HashMap<String, ImportTarget>,
}

/// Lex, parse, analyze, compile, and run an in-memory source string.
pub fn run_source(source: &str) -> RunResult {
    let lexed = lexer::lex(source);
    if !lexed.diagnostics.is_empty() {
        return RunResult {
            diagnostics: lexed.diagnostics,
            execution: None,
            sources: Vec::new(),
        };
    }

    let parsed = parser::parse(lexed.tokens);
    if !parsed.diagnostics.is_empty() {
        return RunResult {
            diagnostics: parsed.diagnostics,
            execution: None,
            sources: Vec::new(),
        };
    }

    let imports = stdlib_imports(&parsed.program);

    let module = LoadedModule {
        id: 0,
        name: "main".to_string(),
        program: parsed.program,
        imports,
    };
    execute_modules(vec![module], 0, Vec::new())
}

/// Load a file and everything it imports, then run it.
pub fn run_file(path: &Path) -> RunResult {
    let mut modules = Vec::new();
    let mut by_path = HashMap::new();
    let mut stack = Vec::new();
    let mut sources = Vec::new();
    let mut diagnostics = Vec::new();

    load_module(
        path,
        &mut modules,
        &mut by_path,
        &mut stack,
        &mut sources,
        &mut diagnostics,
    );

    if !diagnostics.is_empty() {
        return RunResult {
            diagnostics,
            execution: None,
            sources,
        };
    }
    if modules.is_empty() {
        return RunResult {
            diagnostics: vec![Diagnostic::error("walang module na nabasa")],
            execution: None,
            sources,
        };
    }

    execute_modules(modules, 0, sources)
}

/// Recursively load a module and its imports. The entry file gets id 0.
fn load_module(
    path: &Path,
    modules: &mut Vec<LoadedModule>,
    by_path: &mut HashMap<PathBuf, usize>,
    stack: &mut Vec<PathBuf>,
    sources: &mut Vec<SourceFile>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<usize> {
    let canonical = match fs::canonicalize(path) {
        Ok(path) => path,
        Err(error) => {
            diagnostics.push(
                Diagnostic::error(format!("hindi mabasa ang file: {error}"))
                    .with_file(path.display().to_string()),
            );
            return None;
        }
    };

    if let Some(id) = by_path.get(&canonical).copied() {
        if stack.contains(&canonical) {
            diagnostics.push(
                Diagnostic::error("paikot ang import ng module")
                    .with_file(canonical.display().to_string())
                    .with_help("tanggalin ang import na bumabalik sa dating module"),
            );
            return None;
        }
        return Some(id);
    }

    let source = match fs::read_to_string(&canonical) {
        Ok(source) => source,
        Err(error) => {
            diagnostics.push(
                Diagnostic::error(format!("hindi mabasa ang file: {error}"))
                    .with_file(canonical.display().to_string()),
            );
            return None;
        }
    };

    let name = canonical.display().to_string();
    sources.push(SourceFile {
        name: name.clone(),
        source: source.clone(),
    });

    let id = modules.len();
    by_path.insert(canonical.clone(), id);

    let lexed = lexer::lex(&source);
    let (program, parse_diagnostics) = if lexed.diagnostics.is_empty() {
        let parsed = parser::parse(lexed.tokens);
        (parsed.program, parsed.diagnostics)
    } else {
        (Program::default(), lexed.diagnostics)
    };

    modules.push(LoadedModule {
        id,
        name: name.clone(),
        program,
        imports: HashMap::new(),
    });

    if !parse_diagnostics.is_empty() {
        diagnostics.extend(
            parse_diagnostics
                .into_iter()
                .map(|diagnostic| diagnostic.with_file(name.clone())),
        );
        return Some(id);
    }

    stack.push(canonical.clone());

    let mut imports = Vec::new();
    for stmt in &modules[id].program.statements {
        if let StmtKind::Import { segments } = &stmt.kind {
            let key = segments.join("/");
            if segments.len() == 1 && builtins::is_stdlib_module(&segments[0]) {
                imports.push((key, None, Some(segments[0].clone())));
            } else {
                imports.push((key, Some(resolve_import(&canonical, segments)), None));
            }
        }
    }

    for (key, path, stdlib) in imports {
        if let Some(name) = stdlib {
            modules[id].imports.insert(key, ImportTarget::Stdlib(name));
        } else if let Some(path) = path
            && let Some(target_id) =
                load_module(&path, modules, by_path, stack, sources, diagnostics)
        {
            modules[id]
                .imports
                .insert(key, ImportTarget::Module(target_id));
        }
    }

    stack.pop();
    Some(id)
}

/// `kunin a/b` in `dir/main.tol` becomes `dir/a/b.tol`; `..` goes up.
fn resolve_import(current: &Path, segments: &[String]) -> PathBuf {
    let mut path = current
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf);
    for segment in segments {
        path.push(segment);
    }
    path.set_extension("tol");
    path
}

/// Analyze and compile every module, then run the entry module.
fn execute_modules(
    modules: Vec<LoadedModule>,
    entry: usize,
    sources: Vec<SourceFile>,
) -> RunResult {
    let mut runtimes = Vec::new();
    let mut all_globals = Vec::new();
    let mut diagnostics = Vec::new();

    for module in &modules {
        let analysis = analyzer::analyze(&module.program);
        if !analysis.diagnostics.is_empty() {
            diagnostics.extend(
                analysis
                    .diagnostics
                    .into_iter()
                    .map(|diagnostic| diagnostic.with_file(module.name.clone())),
            );
            continue;
        }

        let globals = global_names(&analysis);
        let compiled = codegen::compile(&module.program, &globals, &module.imports, module.id);
        if !compiled.diagnostics.is_empty() {
            diagnostics.extend(
                compiled
                    .diagnostics
                    .into_iter()
                    .map(|diagnostic| diagnostic.with_file(module.name.clone())),
            );
            continue;
        }

        let function = Rc::new(Function::new(
            module.name.clone(),
            0,
            0,
            module.id,
            compiled.chunk,
        ));
        runtimes.push(ModuleRuntime {
            name: module.name.clone(),
            function,
            global_names: globals.clone(),
        });
        all_globals.extend(initial_globals(&globals));
    }

    if !diagnostics.is_empty() {
        return RunResult {
            diagnostics,
            execution: None,
            sources,
        };
    }

    match Vm::new(runtimes, all_globals, builtins::stdlib()).run(entry) {
        Ok(execution) => RunResult {
            diagnostics: Vec::new(),
            execution: Some(execution),
            sources,
        },
        Err(error) => RunResult {
            diagnostics: vec![
                Diagnostic::error(error.message).with_label(error.span, "dito nangyari"),
            ],
            execution: None,
            sources,
        },
    }
}

/// Resolve the standard library imports of a program.
fn stdlib_imports(program: &Program) -> HashMap<String, ImportTarget> {
    let mut imports = HashMap::new();
    for stmt in &program.statements {
        if let StmtKind::Import { segments } = &stmt.kind
            && segments.len() == 1
            && builtins::is_stdlib_module(&segments[0])
        {
            imports.insert(
                segments.join("/"),
                ImportTarget::Stdlib(segments[0].clone()),
            );
        }
    }
    imports
}

/// The result of one REPL evaluation.
#[derive(Debug, Default)]
pub struct EvalResult {
    pub diagnostics: Vec<Diagnostic>,
    pub value: Option<Value>,
}

/// A persistent REPL session: globals and declarations survive between inputs.
pub struct Session {
    /// Everything entered so far, used to resolve names and catch collisions.
    program: Program,
    global_names: Vec<String>,
    globals: Vec<Value>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        let global_names: Vec<String> = analyzer::PRELUDE
            .iter()
            .map(|name| (*name).to_string())
            .collect();
        let globals = initial_globals(&global_names);
        Self {
            program: Program::default(),
            global_names,
            globals,
        }
    }

    /// Evaluate one input. A failed input leaves the session unchanged.
    pub fn eval(&mut self, source: &str) -> EvalResult {
        let lexed = lexer::lex(source);
        if !lexed.diagnostics.is_empty() {
            return EvalResult {
                diagnostics: lexed.diagnostics,
                value: None,
            };
        }

        let parsed = parser::parse(lexed.tokens);
        if !parsed.diagnostics.is_empty() {
            return EvalResult {
                diagnostics: parsed.diagnostics,
                value: None,
            };
        }
        if parsed.program.statements.is_empty() {
            return EvalResult::default();
        }

        let history_len = self.program.statements.len();
        let globals_len = self.globals.len();
        self.program
            .statements
            .extend(parsed.program.statements.iter().cloned());

        let analysis = analyzer::analyze(&self.program);
        if !analysis.diagnostics.is_empty() {
            self.program.statements.truncate(history_len);
            return EvalResult {
                diagnostics: analysis.diagnostics,
                value: None,
            };
        }

        let names = global_names(&analysis);
        while self.globals.len() < names.len() {
            self.globals.push(Value::Null);
        }
        let previous_names = std::mem::replace(&mut self.global_names, names);

        let snippet = Program {
            statements: parsed.program.statements,
        };
        let imports = stdlib_imports(&snippet);
        let compiled = codegen::compile_repl(&snippet, &self.global_names, &imports, 0);
        if !compiled.diagnostics.is_empty() {
            self.program.statements.truncate(history_len);
            self.globals.truncate(globals_len);
            self.global_names = previous_names;
            return EvalResult {
                diagnostics: compiled.diagnostics,
                value: None,
            };
        }

        let function = Rc::new(Function::new("repl", 0, 0, 0, compiled.chunk));
        let module = ModuleRuntime {
            name: "repl".to_string(),
            function,
            global_names: self.global_names.clone(),
        };
        let globals = std::mem::take(&mut self.globals);
        let backup = globals.clone();

        match Vm::new(vec![module], globals, builtins::stdlib()).run(0) {
            Ok(result) => {
                self.globals = result.globals;
                EvalResult {
                    diagnostics: Vec::new(),
                    value: Some(result.value),
                }
            }
            Err(error) => {
                self.globals = backup;
                self.globals.truncate(globals_len);
                self.global_names = previous_names;
                self.program.statements.truncate(history_len);
                EvalResult {
                    diagnostics: vec![
                        Diagnostic::error(error.message).with_label(error.span, "dito nangyari"),
                    ],
                    value: None,
                }
            }
        }
    }
}

/// The global slot names, in slot order: prelude names first, then user
/// declarations.
fn global_names(analysis: &Analysis) -> Vec<String> {
    let mut names: Vec<String> = analyzer::PRELUDE
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    for name in &analysis.globals {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    names
}

/// The initial value of each global slot.
fn initial_globals(names: &[String]) -> Vec<Value> {
    names
        .iter()
        .map(|name| builtins::prelude_value(name).unwrap_or(Value::Null))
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
    fn resolves_stdlib_modules() {
        let execution = run("kunin file\nang x = file");
        assert!(matches!(first_user_global(&execution), Value::Module(_)));
    }

    #[test]
    fn all_stdlib_modules_are_reachable() {
        for module in ["file", "oras", "sistema", "math", "teksto"] {
            let execution = run(&format!("kunin {module}\nang x = {module}"));
            assert!(
                matches!(first_user_global(&execution), Value::Module(_)),
                "{module}"
            );
        }
    }

    #[test]
    fn allows_shadowing_prelude_modules() {
        let execution = run("ang isulat = 5\nang x = isulat + 1");
        assert_eq!(execution.globals[analyzer::PRELUDE.len()], Value::Int(6));
    }

    #[test]
    fn calls_native_functions() {
        let result = run_source("isulatln()");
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
    fn creates_lists_with_literals() {
        let execution = run("ang xs = []\nxs.dagdag(1)\nang n = xs.haba()");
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

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tol_driver_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn imports_relative_modules() {
        let dir = temp_dir("relative");
        fs::write(
            dir.join("main.tol"),
            "kunin my_lib\nang x = my_lib.doble(5)",
        )
        .unwrap();
        fs::write(dir.join("my_lib.tol"), "paraan doble(n):\n    ibalik n * 2").unwrap();

        let result = run_file(&dir.join("main.tol"));
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let execution = result.execution.expect("execution");
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Int(10)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn imports_nested_and_parent_paths() {
        let dir = temp_dir("nested");
        fs::create_dir_all(dir.join("sub/lib")).unwrap();
        fs::write(
            dir.join("sub/main.tol"),
            "kunin ../shared\nkunin lib/tools\nang x = shared.isa() + tools.dalawa()",
        )
        .unwrap();
        fs::write(dir.join("shared.tol"), "paraan isa():\n    ibalik 1").unwrap();
        fs::write(
            dir.join("sub/lib/tools.tol"),
            "paraan dalawa():\n    ibalik 2",
        )
        .unwrap();

        let result = run_file(&dir.join("sub/main.tol"));
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let execution = result.execution.expect("execution");
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 2],
            Value::Int(3)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_import_cycles() {
        let dir = temp_dir("cycle");
        fs::write(dir.join("a.tol"), "kunin b").unwrap();
        fs::write(dir.join("b.tol"), "kunin a").unwrap();

        let result = run_file(&dir.join("a.tol"));
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("paikot")),
            "{:?}",
            result.diagnostics
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_module_globals_separate() {
        let dir = temp_dir("separate");
        fs::write(
            dir.join("main.tol"),
            "kunin my_lib\nang lihim = 2\nang x = my_lib.lihim",
        )
        .unwrap();
        fs::write(dir.join("my_lib.tol"), "ang lihim = 1").unwrap();

        let result = run_file(&dir.join("main.tol"));
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let execution = result.execution.expect("execution");
        // std, my_lib, lihim, x
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 2],
            Value::Int(1)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_the_old_stdlib_import_syntax() {
        let result = run_source("kunin /io");
        assert!(!result.diagnostics.is_empty());
    }

    #[test]
    fn file_module_round_trips() {
        let dir = temp_dir("file");
        let path = dir.join("halimbawa.txt").display().to_string();
        let result = run_source(&format!(
            "kunin file\nfile.isulat(\"{path}\", \"Kumusta\")\nfile.idagdag(\"{path}\", \", mundo\")\nang x = file.basahin(\"{path}\")"
        ));

        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let execution = result.execution.expect("execution");
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::str("Kumusta, mundo")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_module_lists_and_deletes() {
        let dir = temp_dir("file_list");
        let path = dir.display().to_string();
        let result = run_source(&format!(
            "kunin file\nfile.isulat(\"{path}/a.txt\", \"a\")\nfile.isulat(\"{path}/b.txt\", \"b\")\nang x = file.ilista(\"{path}\").haba()\nfile.burahin(\"{path}/a.txt\")\nfile.burahin(\"{path}/b.txt\")\nfile.burahinDirektoryo(\"{path}\")"
        ));

        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let execution = result.execution.expect("execution");
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Int(2)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn system_and_time_modules_work() {
        let result = run_source(
            "kunin oras\nkunin sistema\nang x = oras.kasalukuyan()\nang y = sistema.kapaligiran(\"PATH\")\nang z = sistema.kapaligiran(\"TOL_WALA_TALAGA\")",
        );

        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let execution = result.execution.expect("execution");
        assert!(matches!(
            execution.globals[analyzer::PRELUDE.len() + 2],
            Value::Float(_)
        ));
        assert!(matches!(
            execution.globals[analyzer::PRELUDE.len() + 3],
            Value::Str(_)
        ));
        assert_eq!(execution.globals[analyzer::PRELUDE.len() + 4], Value::Null);
    }

    #[test]
    fn math_module_works() {
        let execution = run(
            "kunin math\nang x = math.pow(2, 10)\nang y = math.sqrt(81)\nang z = math.random()\nang p = math.PI",
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::Float(1024.0)
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 2],
            Value::Float(9.0)
        );
        assert!(
            matches!(execution.globals[analyzer::PRELUDE.len() + 3], Value::Float(v) if (0.0..1.0).contains(&v))
        );
        assert!(
            matches!(execution.globals[analyzer::PRELUDE.len() + 4], Value::Float(v) if (std::f64::consts::PI - 0.01..std::f64::consts::PI + 0.01).contains(&v))
        );
    }

    #[test]
    fn session_keeps_state_between_inputs() {
        let mut session = Session::new();
        assert!(session.eval("ang x = 1").diagnostics.is_empty());

        let result = session.eval("x + 1");
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert_eq!(result.value, Some(Value::Int(2)));
    }

    #[test]
    fn session_keeps_functions() {
        let mut session = Session::new();
        assert!(
            session
                .eval("paraan doble(n):\n    ibalik n * 2")
                .diagnostics
                .is_empty()
        );

        let result = session.eval("doble(21)");
        assert_eq!(result.value, Some(Value::Int(42)));
    }

    #[test]
    fn session_survives_runtime_errors() {
        let mut session = Session::new();
        session.eval("ang x = 1");

        let failed = session.eval("ang y = \"a\" - 1");
        assert!(!failed.diagnostics.is_empty());

        assert_eq!(session.eval("x").value, Some(Value::Int(1)));
    }

    #[test]
    fn session_rejects_redeclaration_without_losing_state() {
        let mut session = Session::new();
        session.eval("ang x = 1");

        let failed = session.eval("ang x = 2");
        assert!(!failed.diagnostics.is_empty());

        assert_eq!(session.eval("x").value, Some(Value::Int(1)));
    }

    #[test]
    fn session_imports_stdlib() {
        let mut session = Session::new();
        assert!(session.eval("kunin math").diagnostics.is_empty());
        assert_eq!(
            session.eval("math.pow(2, 10)").value,
            Some(Value::Float(1024.0))
        );
    }

    #[test]
    fn session_instance_fields_can_hold_functions() {
        let mut session = Session::new();
        for input in [
            "paraan helloworld():\n    ibalik 7",
            "klase Bago",
            "ang klas = Bago()",
            "klas.helloworld = helloworld",
        ] {
            let result = session.eval(input);
            assert!(result.diagnostics.is_empty(), "{input}: {result:?}");
        }

        assert_eq!(session.eval("klas.helloworld()").value, Some(Value::Int(7)));
    }

    #[test]
    fn teksto_module_works() {
        let execution = run(
            "kunin teksto\nang x = teksto.gawingMalalaki(\"abc\")\nang y = teksto.hatiin(\"a,b,c\", \",\")\nang z = teksto.piraso(\"Kumusta\", 0, 3)\nang w = teksto.naglalaman(\"Kumusta\", \"mus\")",
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 1],
            Value::str("ABC")
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 2].to_string(),
            "[a, b, c]"
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 3],
            Value::str("Kum")
        );
        assert_eq!(
            execution.globals[analyzer::PRELUDE.len() + 4],
            Value::Bool(true)
        );
    }
}
