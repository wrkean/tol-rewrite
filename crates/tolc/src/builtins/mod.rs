//! Native functions and the standard library registry.
//!
//! A module is declared once, here, with its name, arity, and documentation
//! string. Nothing else may disagree with it.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::vm::{list::List, value::Value};

/// How many arguments a native function accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arity {
    Exact(usize),
    AtLeast(usize),
}

impl Arity {
    fn accepts(self, count: usize) -> bool {
        match self {
            Arity::Exact(expected) => count == expected,
            Arity::AtLeast(minimum) => count >= minimum,
        }
    }

    fn describe(self) -> String {
        match self {
            Arity::Exact(expected) => format!("eksaktong {expected} na argumento"),
            Arity::AtLeast(minimum) => format!("hindi bababa sa {minimum} na argumento"),
        }
    }
}

/// The Rust implementation of a native function.
pub type NativeFn = fn(&[Value]) -> Result<Value, String>;

/// A function implemented in Rust and exposed to Tol.
#[derive(Clone, Debug)]
pub struct NativeFunction {
    pub name: &'static str,
    pub arity: Arity,
    pub func: NativeFn,
}

impl PartialEq for NativeFunction {
    fn eq(&self, other: &Self) -> bool {
        // Function pointers don't compare meaningfully; identity is the
        // declared name and arity.
        self.name == other.name && self.arity == other.arity
    }
}

impl NativeFunction {
    /// Check the arity and call the implementation.
    pub fn call(&self, args: &[Value]) -> Result<Value, String> {
        if !self.arity.accepts(args.len()) {
            return Err(format!(
                "ang `{}` ay tumatanggap ng {}, nakuha ang {}",
                self.name,
                self.arity.describe(),
                args.len()
            ));
        }
        (self.func)(args)
    }
}

/// A named collection of values, such as `std` or `std.io`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Module {
    pub name: String,
    pub fields: HashMap<String, Value>,
}

impl Module {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fields: HashMap::new(),
        }
    }

    pub fn insert(&mut self, name: impl Into<String>, value: Value) {
        self.fields.insert(name.into(), value);
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields.get(name)
    }
}

fn native(name: &'static str, arity: Arity, func: NativeFn) -> Value {
    Value::NativeFunction(Rc::new(NativeFunction { name, arity, func }))
}

/// The names of the importable standard library modules.
pub const MODULES: &[&str] = &["io", "file", "oras", "sistema", "math", "teksto"];

/// Whether `name` is a standard library module.
pub fn is_stdlib_module(name: &str) -> bool {
    MODULES.contains(&name)
}

/// The value of a prelude name, if it is one.
pub fn prelude_value(name: &str) -> Option<Value> {
    match name {
        "isulat" => Some(native("isulat", Arity::AtLeast(1), isulat)),
        "isulatln" => Some(native("isulatln", Arity::AtLeast(1), isulatln)),
        "input" => Some(native("input", Arity::Exact(0), input)),
        _ => None,
    }
}

/// Every importable standard library module.
pub fn stdlib() -> HashMap<String, Value> {
    [
        ("io", io_module()),
        ("file", file_module()),
        ("oras", oras_module()),
        ("sistema", sistema_module()),
        ("math", math_module()),
        ("teksto", teksto_module()),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value))
    .collect()
}

/// The `std.io` module.
pub fn io_module() -> Value {
    let mut io = Module::new("io");
    io.insert("isulat", native("isulat", Arity::AtLeast(1), isulat));
    io.insert("isulatln", native("isulatln", Arity::AtLeast(1), isulatln));
    io.insert("input", native("input", Arity::Exact(0), input));
    Value::Module(Rc::new(io))
}

fn isulat(args: &[Value]) -> Result<Value, String> {
    let message = format_args(args)?;
    print!("{message}");
    Ok(Value::Null)
}

fn isulatln(args: &[Value]) -> Result<Value, String> {
    let message = format_args(args)?;
    println!("{message}");
    Ok(Value::Null)
}

fn input(_args: &[Value]) -> Result<Value, String> {
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .map_err(|error| format!("hindi mabasa ang input: {error}"))?;
    let line = line.trim_end_matches(['\n', '\r']).to_string();
    Ok(Value::from(line))
}

fn string_arg(args: &[Value], index: usize) -> Result<String, String> {
    match args.get(index) {
        Some(Value::Str(value)) => Ok(value.to_string()),
        Some(other) => Err(format!(
            "inaasahan ang teksto, nakuha ang {}",
            other.type_name()
        )),
        None => Err("kulang ang argumento".to_string()),
    }
}

fn list_value(items: Vec<Value>) -> Value {
    Value::List(Rc::new(RefCell::new(List::new(items))))
}

/// The `std.file` module.
pub fn file_module() -> Value {
    let mut file = Module::new("file");
    file.insert("isulat", native("isulat", Arity::Exact(2), file_isulat));
    file.insert("basahin", native("basahin", Arity::Exact(1), file_basahin));
    file.insert("idagdag", native("idagdag", Arity::Exact(2), file_idagdag));
    file.insert(
        "gawingDirektoryo",
        native("gawingDirektoryo", Arity::Exact(1), file_gawing_direktoryo),
    );
    file.insert("ilista", native("ilista", Arity::Exact(1), file_ilista));
    file.insert("burahin", native("burahin", Arity::Exact(1), file_burahin));
    file.insert(
        "burahinDirektoryo",
        native(
            "burahinDirektoryo",
            Arity::Exact(1),
            file_burahin_direktoryo,
        ),
    );
    Value::Module(Rc::new(file))
}

fn file_isulat(args: &[Value]) -> Result<Value, String> {
    let path = string_arg(args, 0)?;
    let content = string_arg(args, 1)?;
    std::fs::write(&path, content)
        .map_err(|error| format!("hindi maisulat ang `{path}`: {error}"))?;
    Ok(Value::Null)
}

fn file_basahin(args: &[Value]) -> Result<Value, String> {
    let path = string_arg(args, 0)?;
    let content = std::fs::read_to_string(&path)
        .map_err(|error| format!("hindi mabasa ang `{path}`: {error}"))?;
    Ok(Value::from(content))
}

fn file_idagdag(args: &[Value]) -> Result<Value, String> {
    use std::io::Write;

    let path = string_arg(args, 0)?;
    let content = string_arg(args, 1)?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| format!("hindi mabuksan ang `{path}`: {error}"))?;
    file.write_all(content.as_bytes())
        .map_err(|error| format!("hindi maisulat ang `{path}`: {error}"))?;
    Ok(Value::Null)
}

fn file_gawing_direktoryo(args: &[Value]) -> Result<Value, String> {
    let path = string_arg(args, 0)?;
    std::fs::create_dir_all(&path)
        .map_err(|error| format!("hindi magawa ang direktoryo `{path}`: {error}"))?;
    Ok(Value::Null)
}

fn file_ilista(args: &[Value]) -> Result<Value, String> {
    let path = string_arg(args, 0)?;
    let entries = std::fs::read_dir(&path)
        .map_err(|error| format!("hindi mabasa ang direktoryo `{path}`: {error}"))?;

    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("hindi mabasa ang entry: {error}"))?;
        names.push(entry.file_name().to_string_lossy().to_string());
    }
    names.sort();
    Ok(list_value(names.into_iter().map(Value::from).collect()))
}

fn file_burahin(args: &[Value]) -> Result<Value, String> {
    let path = string_arg(args, 0)?;
    std::fs::remove_file(&path).map_err(|error| format!("hindi mabura ang `{path}`: {error}"))?;
    Ok(Value::Null)
}

fn file_burahin_direktoryo(args: &[Value]) -> Result<Value, String> {
    let path = string_arg(args, 0)?;
    std::fs::remove_dir_all(&path)
        .map_err(|error| format!("hindi mabura ang `{path}`: {error}"))?;
    Ok(Value::Null)
}

/// The `std.oras` module.
pub fn oras_module() -> Value {
    let mut oras = Module::new("oras");
    oras.insert(
        "kasalukuyan",
        native("kasalukuyan", Arity::Exact(0), oras_kasalukuyan),
    );
    oras.insert("matulog", native("matulog", Arity::Exact(1), oras_matulog));
    Value::Module(Rc::new(oras))
}

fn oras_kasalukuyan(_args: &[Value]) -> Result<Value, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| format!("mali ang oras ng sistema: {error}"))?;
    Ok(Value::Float(now.as_secs_f64()))
}

fn oras_matulog(args: &[Value]) -> Result<Value, String> {
    let seconds = match args.first() {
        Some(Value::Int(value)) => *value as f64,
        Some(Value::Float(value)) => *value,
        Some(other) => {
            return Err(format!(
                "inaasahan ang numero, nakuha ang {}",
                other.type_name()
            ));
        }
        None => return Err("kulang ang argumento".to_string()),
    };
    if seconds < 0.0 {
        return Err("hindi pwedeng negatibo ang oras".to_string());
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(seconds));
    Ok(Value::Null)
}

/// The `std.sistema` module.
pub fn sistema_module() -> Value {
    let mut sistema = Module::new("sistema");
    sistema.insert(
        "kapaligiran",
        native("kapaligiran", Arity::Exact(1), sistema_kapaligiran),
    );
    sistema.insert(
        "mgaArgumento",
        native("mgaArgumento", Arity::Exact(0), sistema_mga_argumento),
    );
    Value::Module(Rc::new(sistema))
}

fn sistema_kapaligiran(args: &[Value]) -> Result<Value, String> {
    let name = string_arg(args, 0)?;
    match std::env::var(&name) {
        Ok(value) => Ok(Value::from(value)),
        Err(std::env::VarError::NotPresent) => Ok(Value::Null),
        Err(error) => Err(format!("hindi mabasa ang `{name}`: {error}")),
    }
}

fn sistema_mga_argumento(_args: &[Value]) -> Result<Value, String> {
    let args: Vec<Value> = std::env::args().map(Value::from).collect();
    Ok(list_value(args))
}

fn number_arg(args: &[Value], index: usize) -> Result<f64, String> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value as f64),
        Some(Value::Float(value)) => Ok(*value),
        Some(other) => Err(format!(
            "inaasahan ang numero, nakuha ang {}",
            other.type_name()
        )),
        None => Err("kulang ang argumento".to_string()),
    }
}

fn int_arg(args: &[Value], index: usize) -> Result<i64, String> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        Some(other) => Err(format!(
            "inaasahan ang numero, nakuha ang {}",
            other.type_name()
        )),
        None => Err("kulang ang argumento".to_string()),
    }
}

/// The `std.math` module.
pub fn math_module() -> Value {
    let mut math = Module::new("math");
    math.insert("PI", Value::Float(std::f64::consts::PI));
    math.insert("E", Value::Float(std::f64::consts::E));
    math.insert("TAU", Value::Float(std::f64::consts::TAU));
    math.insert("PHI", Value::Float((1.0 + 5.0_f64.sqrt()) / 2.0));

    math.insert("abs", native("abs", Arity::Exact(1), math_abs));
    math.insert("sqrt", native("sqrt", Arity::Exact(1), math_sqrt));
    math.insert("pow", native("pow", Arity::Exact(2), math_pow));
    math.insert("min", native("min", Arity::Exact(2), math_min));
    math.insert("max", native("max", Arity::Exact(2), math_max));
    math.insert("floor", native("floor", Arity::Exact(1), math_floor));
    math.insert("ceil", native("ceil", Arity::Exact(1), math_ceil));
    math.insert("round", native("round", Arity::Exact(1), math_round));
    math.insert("exp", native("exp", Arity::Exact(1), math_exp));
    math.insert("log", native("log", Arity::Exact(1), math_log));
    math.insert("sin", native("sin", Arity::Exact(1), math_sin));
    math.insert("cos", native("cos", Arity::Exact(1), math_cos));
    math.insert("tan", native("tan", Arity::Exact(1), math_tan));
    math.insert("lerp", native("lerp", Arity::Exact(3), math_lerp));
    math.insert("random", native("random", Arity::Exact(0), math_random));

    Value::Module(Rc::new(math))
}

fn math_abs(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.abs()))
}

fn math_sqrt(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.sqrt()))
}

fn math_pow(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(
        number_arg(args, 0)?.powf(number_arg(args, 1)?),
    ))
}

fn math_min(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.min(number_arg(args, 1)?)))
}

fn math_max(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.max(number_arg(args, 1)?)))
}

fn math_floor(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.floor()))
}

fn math_ceil(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.ceil()))
}

fn math_round(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.round()))
}

fn math_exp(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.exp()))
}

fn math_log(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.ln()))
}

fn math_sin(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.sin()))
}

fn math_cos(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.cos()))
}

fn math_tan(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(number_arg(args, 0)?.tan()))
}

fn math_lerp(args: &[Value]) -> Result<Value, String> {
    let a = number_arg(args, 0)?;
    let b = number_arg(args, 1)?;
    let t = number_arg(args, 2)?;
    Ok(Value::Float(a + (b - a) * t))
}

fn math_random(_args: &[Value]) -> Result<Value, String> {
    Ok(Value::Float(rand::random::<f64>()))
}

/// The `std.teksto` module.
pub fn teksto_module() -> Value {
    let mut teksto = Module::new("teksto");
    teksto.insert(
        "gawingMalalaki",
        native("gawingMalalaki", Arity::Exact(1), teksto_upper),
    );
    teksto.insert(
        "gawingMaliit",
        native("gawingMaliit", Arity::Exact(1), teksto_lower),
    );
    teksto.insert("gupitin", native("gupitin", Arity::Exact(1), teksto_trim));
    teksto.insert("hatiin", native("hatiin", Arity::Exact(2), teksto_split));
    teksto.insert(
        "palitan",
        native("palitan", Arity::Exact(3), teksto_replace),
    );
    teksto.insert("piraso", native("piraso", Arity::Exact(3), teksto_slice));
    teksto.insert(
        "naglalaman",
        native("naglalaman", Arity::Exact(2), teksto_contains),
    );
    teksto.insert(
        "nagsisimulaSa",
        native("nagsisimulaSa", Arity::Exact(2), teksto_starts_with),
    );
    teksto.insert(
        "nagtataposSa",
        native("nagtataposSa", Arity::Exact(2), teksto_ends_with),
    );
    teksto.insert("ulitin", native("ulitin", Arity::Exact(2), teksto_repeat));
    Value::Module(Rc::new(teksto))
}

fn teksto_upper(args: &[Value]) -> Result<Value, String> {
    Ok(Value::from(string_arg(args, 0)?.to_uppercase()))
}

fn teksto_lower(args: &[Value]) -> Result<Value, String> {
    Ok(Value::from(string_arg(args, 0)?.to_lowercase()))
}

fn teksto_trim(args: &[Value]) -> Result<Value, String> {
    Ok(Value::from(string_arg(args, 0)?.trim()))
}

fn teksto_split(args: &[Value]) -> Result<Value, String> {
    let text = string_arg(args, 0)?;
    let separator = string_arg(args, 1)?;
    if separator.is_empty() {
        return Err("hindi pwedeng walang laman ang separator".to_string());
    }
    let parts: Vec<Value> = text.split(&separator).map(Value::from).collect();
    Ok(list_value(parts))
}

fn teksto_replace(args: &[Value]) -> Result<Value, String> {
    let text = string_arg(args, 0)?;
    let from = string_arg(args, 1)?;
    let to = string_arg(args, 2)?;
    Ok(Value::from(text.replace(&from, &to)))
}

fn teksto_slice(args: &[Value]) -> Result<Value, String> {
    let text = string_arg(args, 0)?;
    let start = int_arg(args, 1)?;
    let end = int_arg(args, 2)?;
    if start < 0 || end < start {
        return Err("mali ang simula o dulo ng piraso".to_string());
    }
    let slice: String = text
        .chars()
        .skip(start as usize)
        .take((end - start) as usize)
        .collect();
    Ok(Value::from(slice))
}

fn teksto_contains(args: &[Value]) -> Result<Value, String> {
    let text = string_arg(args, 0)?;
    let needle = string_arg(args, 1)?;
    Ok(Value::Bool(text.contains(&needle)))
}

fn teksto_starts_with(args: &[Value]) -> Result<Value, String> {
    let text = string_arg(args, 0)?;
    let prefix = string_arg(args, 1)?;
    Ok(Value::Bool(text.starts_with(&prefix)))
}

fn teksto_ends_with(args: &[Value]) -> Result<Value, String> {
    let text = string_arg(args, 0)?;
    let suffix = string_arg(args, 1)?;
    Ok(Value::Bool(text.ends_with(&suffix)))
}

fn teksto_repeat(args: &[Value]) -> Result<Value, String> {
    let text = string_arg(args, 0)?;
    let times = int_arg(args, 1)?;
    if times < 0 {
        return Err("hindi pwedeng negatibo ang bilang ng ulit".to_string());
    }
    Ok(Value::from(text.repeat(times as usize)))
}

fn format_args(args: &[Value]) -> Result<String, String> {
    let Some((format, rest)) = args.split_first() else {
        return Err("kulang ang argumento".to_string());
    };
    let Value::Str(format) = format else {
        return Err(format!(
            "inaasahan ang teksto bilang unang argumento, nakuha ang {}",
            format.type_name()
        ));
    };
    format_message(format, rest)
}

/// Replace each `{}` in `format` with the next argument, in order.
pub fn format_message(format: &str, args: &[Value]) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = args.iter();
    let mut chars = format.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '{' && chars.peek() == Some(&'}') {
            chars.next();
            let arg = rest
                .next()
                .ok_or_else(|| "kulang ang argumento para sa `{}`".to_string())?;
            out.push_str(&arg.to_string());
        } else {
            out.push(c);
        }
    }

    if rest.next().is_some() {
        return Err("sobra ang argumento".to_string());
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_placeholders_in_order() {
        let args = [Value::Int(1), Value::str("dalawa")];
        assert_eq!(
            format_message("isa: {}, dalawa: {}", &args).unwrap(),
            "isa: 1, dalawa: dalawa"
        );
    }

    #[test]
    fn formats_without_placeholders() {
        assert_eq!(
            format_message("Kumusta mundo", &[]).unwrap(),
            "Kumusta mundo"
        );
    }

    #[test]
    fn rejects_missing_arguments() {
        assert!(format_message("{} {}", &[Value::Int(1)]).is_err());
    }

    #[test]
    fn rejects_extra_arguments() {
        assert!(format_message("{}", &[Value::Int(1), Value::Int(2)]).is_err());
    }

    #[test]
    fn io_exposes_functions() {
        let Value::Module(io) = io_module() else {
            panic!("expected module");
        };
        assert!(io.get("isulatln").is_some());
    }

    #[test]
    fn arity_is_checked_before_calling() {
        let Value::Module(io) = io_module() else {
            panic!("expected module");
        };
        let Some(Value::NativeFunction(isulatln)) = io.get("isulatln") else {
            panic!("expected native function");
        };
        let error = isulatln.call(&[]).unwrap_err();
        assert!(error.contains("hindi bababa sa 1"), "{error}");
    }
}
