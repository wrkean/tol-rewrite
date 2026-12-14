//! Runtime values.
//!
//! Tol is dynamically typed: a value knows its type at runtime and the VM
//! checks each operation. Strings are reference-counted so cloning a value is
//! cheap; identifier and global names are interned at compile time instead of
//! interning every runtime string (which would grow forever without a GC).

use std::{cell::RefCell, cmp::Ordering, fmt, rc::Rc};

use crate::builtins::{Module, NativeFunction};

use super::class::{Class, Instance};
use super::function::{Closure, Function};
use super::iterators::TolIterator;
use super::list::List;
use super::range::Range;

/// A Tol runtime value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<Box<str>>),
    List(Rc<RefCell<List>>),
    Range(Rc<Range>),
    Iterator(Rc<RefCell<TolIterator>>),
    Function(Rc<Function>),
    Closure(Rc<Closure>),
    Class(Rc<Class>),
    Instance(Rc<RefCell<Instance>>),
    NativeFunction(Rc<NativeFunction>),
    Module(Rc<Module>),
}

impl Value {
    /// Build a string value.
    pub fn str(value: impl AsRef<str>) -> Self {
        Value::Str(Rc::new(Box::from(value.as_ref())))
    }

    /// The Tagalog name of this value's type.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "wala",
            Value::Bool(_) => "bool",
            Value::Int(_) => "numero",
            Value::Float(_) => "lutang",
            Value::Str(_) => "teksto",
            Value::List(_) => "lista",
            Value::Range(_) => "sakop",
            Value::Iterator(_) => "iterator",
            Value::Function(_) => "paraan",
            Value::Closure(_) => "paraan",
            Value::Class(_) => "klase",
            Value::Instance(_) => "instance",
            Value::NativeFunction(_) => "paraang native",
            Value::Module(_) => "module",
        }
    }

    /// Interpret the value as a condition. Only `bool` is accepted.
    #[inline]
    pub fn as_bool(&self) -> Result<bool, ValueError> {
        match self {
            Value::Bool(value) => Ok(*value),
            other => Err(ValueError {
                message: format!("inaasahan ang `bool`, nakuha ang {}", other.type_name()),
            }),
        }
    }

    #[inline]
    pub fn plus(self, right: Self) -> Result<Self, ValueError> {
        use Value::*;
        match (self, right) {
            (Int(a), Int(b)) => Ok(Int(a.wrapping_add(b))),
            (Int(a), Float(b)) => Ok(Float(a as f64 + b)),
            (Float(a), Int(b)) => Ok(Float(a + b as f64)),
            (Float(a), Float(b)) => Ok(Float(a + b)),
            (Str(a), Str(b)) => {
                let mut out = String::with_capacity(a.len() + b.len());
                out.push_str(&a);
                out.push_str(&b);
                Ok(Str(Rc::new(out.into_boxed_str())))
            }
            (left, right) => Err(ValueError::binary("+", &left, &right)),
        }
    }

    #[inline]
    pub fn minus(self, right: Self) -> Result<Self, ValueError> {
        use Value::*;
        match (self, right) {
            (Int(a), Int(b)) => Ok(Int(a.wrapping_sub(b))),
            (Int(a), Float(b)) => Ok(Float(a as f64 - b)),
            (Float(a), Int(b)) => Ok(Float(a - b as f64)),
            (Float(a), Float(b)) => Ok(Float(a - b)),
            (left, right) => Err(ValueError::binary("-", &left, &right)),
        }
    }

    #[inline]
    pub fn times(self, right: Self) -> Result<Self, ValueError> {
        use Value::*;
        match (self, right) {
            (Int(a), Int(b)) => Ok(Int(a.wrapping_mul(b))),
            (Int(a), Float(b)) => Ok(Float(a as f64 * b)),
            (Float(a), Int(b)) => Ok(Float(a * b as f64)),
            (Float(a), Float(b)) => Ok(Float(a * b)),
            (left, right) => Err(ValueError::binary("*", &left, &right)),
        }
    }

    #[inline]
    pub fn divide(self, right: Self) -> Result<Self, ValueError> {
        use Value::*;
        match (self, right) {
            (Int(_), Int(0)) => Err(ValueError::message("hindi pwedeng hatiin sa sero")),
            (Int(a), Int(b)) => Ok(Int(a.wrapping_div(b))),
            (Int(a), Float(b)) => Ok(Float(a as f64 / b)),
            (Float(a), Int(b)) => Ok(Float(a / b as f64)),
            (Float(a), Float(b)) => Ok(Float(a / b)),
            (left, right) => Err(ValueError::binary("/", &left, &right)),
        }
    }

    #[inline]
    pub fn modulo(self, right: Self) -> Result<Self, ValueError> {
        use Value::*;
        match (self, right) {
            (Int(_), Int(0)) => Err(ValueError::message("hindi pwedeng hatiin sa sero")),
            (Int(a), Int(b)) => Ok(Int(a.wrapping_rem(b))),
            (Int(a), Float(b)) => Ok(Float(a as f64 % b)),
            (Float(a), Int(b)) => Ok(Float(a % b as f64)),
            (Float(a), Float(b)) => Ok(Float(a % b)),
            (left, right) => Err(ValueError::binary("%", &left, &right)),
        }
    }

    #[inline]
    pub fn negate(self) -> Result<Self, ValueError> {
        match self {
            Value::Int(value) => Ok(Value::Int(value.wrapping_neg())),
            Value::Float(value) => Ok(Value::Float(-value)),
            other => Err(ValueError {
                message: format!("hindi pwedeng gawing negatibo ang {}", other.type_name()),
            }),
        }
    }

    #[inline]
    pub fn logical_not(self) -> Result<Self, ValueError> {
        self.as_bool().map(|value| Value::Bool(!value))
    }

    /// Equality with numeric cross-type comparison (`1 == 1.0`).
    #[inline]
    pub fn equals(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Int(a), Value::Float(b)) => *a as f64 == *b,
            (Value::Float(a), Value::Int(b)) => *a == *b as f64,
            _ => self == other,
        }
    }

    /// Ordering for numbers and strings.
    #[inline]
    pub fn compare(&self, other: &Self) -> Result<Ordering, ValueError> {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => Ok(a.cmp(b)),
            (Value::Int(a), Value::Float(b)) => (*a as f64)
                .partial_cmp(b)
                .ok_or_else(|| ValueError::message("hindi maihahambing ang mga numero")),
            (Value::Float(a), Value::Int(b)) => a
                .partial_cmp(&(*b as f64))
                .ok_or_else(|| ValueError::message("hindi maihahambing ang mga numero")),
            (Value::Float(a), Value::Float(b)) => a
                .partial_cmp(b)
                .ok_or_else(|| ValueError::message("hindi maihahambing ang mga numero")),
            (Value::Str(a), Value::Str(b)) => Ok(a.cmp(b)),
            (left, right) => Err(ValueError {
                message: format!(
                    "hindi maihahambing ang {} at {}",
                    left.type_name(),
                    right.type_name()
                ),
            }),
        }
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Value::str(value)
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Value::Str(Rc::new(value.into_boxed_str()))
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => f.write_str("wala"),
            Value::Bool(true) => f.write_str("totoo"),
            Value::Bool(false) => f.write_str("mali"),
            Value::Int(value) => write!(f, "{value}"),
            Value::Float(value) => write!(f, "{value}"),
            Value::Str(value) => f.write_str(value),
            Value::List(list) => write!(f, "{}", list.borrow()),
            Value::Range(range) => write!(f, "{range}"),
            Value::Iterator(iterator) => write!(f, "{}", iterator.borrow()),
            Value::Function(function) => write!(f, "<paraan {}>", function.name),
            Value::Closure(closure) => write!(f, "{closure}"),
            Value::Class(class) => write!(f, "<klase {}>", class.name),
            Value::Instance(instance) => write!(f, "<{}>", instance.borrow().class.name),
            Value::NativeFunction(function) => write!(f, "<paraan {}>", function.name),
            Value::Module(module) => write!(f, "<module {}>", module.name),
        }
    }
}

/// An error raised by an operation on values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueError {
    pub message: String,
}

impl ValueError {
    pub fn message(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    fn binary(op: &str, left: &Value, right: &Value) -> Self {
        Self {
            message: format!(
                "hindi pwede ang `{op}` sa {} at {}",
                left.type_name(),
                right.type_name()
            ),
        }
    }
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ValueError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promotes_int_and_float() {
        assert_eq!(
            Value::Int(1).plus(Value::Float(2.5)).unwrap(),
            Value::Float(3.5)
        );
        assert_eq!(
            Value::Float(1.5).plus(Value::Int(2)).unwrap(),
            Value::Float(3.5)
        );
    }

    #[test]
    fn concatenates_strings() {
        assert_eq!(
            Value::str("Kumusta, ").plus(Value::str("mundo")).unwrap(),
            Value::str("Kumusta, mundo")
        );
    }

    #[test]
    fn rejects_invalid_operands() {
        let error = Value::str("a").minus(Value::Int(1)).unwrap_err();
        assert!(error.message.contains("`-`"));
        assert!(error.message.contains("teksto"));
    }

    #[test]
    fn rejects_division_by_zero() {
        assert!(Value::Int(1).divide(Value::Int(0)).is_err());
        assert!(Value::Int(1).modulo(Value::Int(0)).is_err());
    }

    #[test]
    fn compares_numbers_across_types() {
        assert_eq!(
            Value::Int(2).compare(&Value::Float(2.5)).unwrap(),
            Ordering::Less
        );
        assert!(Value::Int(1).equals(&Value::Float(1.0)));
    }

    #[test]
    fn conditions_require_bool() {
        assert!(Value::Bool(true).as_bool().unwrap());
        assert!(Value::Int(1).as_bool().is_err());
    }

    #[test]
    fn value_is_compact() {
        assert!(
            std::mem::size_of::<Value>() <= 16,
            "Value grew to {} bytes",
            std::mem::size_of::<Value>()
        );
    }

    #[test]
    fn reports_type_names() {
        assert_eq!(Value::Null.type_name(), "wala");
        assert_eq!(Value::str("x").type_name(), "teksto");
    }
}
