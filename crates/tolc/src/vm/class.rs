//! Classes and instances.

use std::{collections::HashMap, rc::Rc};

use super::value::Value;

/// A class: a name and its methods.
#[derive(Debug, PartialEq)]
pub struct Class {
    pub name: String,
    pub methods: HashMap<String, Value>,
}

impl Class {
    pub fn new(name: impl Into<String>, methods: HashMap<String, Value>) -> Self {
        Self {
            name: name.into(),
            methods,
        }
    }

    pub fn method(&self, name: &str) -> Option<&Value> {
        self.methods.get(name)
    }
}

/// An instance: a class plus its own fields.
#[derive(Debug, PartialEq)]
pub struct Instance {
    pub class: Rc<Class>,
    pub fields: HashMap<String, Value>,
}

impl Instance {
    pub fn new(class: Rc<Class>) -> Self {
        Self {
            class,
            fields: HashMap::new(),
        }
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields.get(name)
    }

    pub fn set(&mut self, name: String, value: Value) {
        self.fields.insert(name, value);
    }
}
