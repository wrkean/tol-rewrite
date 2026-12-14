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

/// The `std` module and everything under it.
pub fn std_module() -> Value {
    let mut std = Module::new("std");
    std.insert("io", io_module());
    Value::Module(Rc::new(std))
}

/// The `Lista` module: constructors for lists.
pub fn list_module() -> Value {
    let mut module = Module::new("Lista");
    module.insert("bago", native("bago", Arity::Exact(0), list_new));
    Value::Module(Rc::new(module))
}

fn list_new(_args: &[Value]) -> Result<Value, String> {
    Ok(Value::List(Rc::new(RefCell::new(List::default()))))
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
    fn std_exposes_io() {
        let std = std_module();
        let Value::Module(std) = std else {
            panic!("expected module");
        };
        let Some(Value::Module(io)) = std.get("io") else {
            panic!("expected io module");
        };
        assert!(io.get("isulatln").is_some());
    }

    #[test]
    fn arity_is_checked_before_calling() {
        let Value::Module(std) = std_module() else {
            panic!("expected module");
        };
        let Some(Value::Module(io)) = std.get("io") else {
            panic!("expected io module");
        };
        let Some(Value::NativeFunction(isulatln)) = io.get("isulatln") else {
            panic!("expected native function");
        };
        let error = isulatln.call(&[]).unwrap_err();
        assert!(error.contains("hindi bababa sa 1"), "{error}");
    }
}
