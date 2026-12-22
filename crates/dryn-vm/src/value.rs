// SPDX-License-Identifier: Zlib

//! Run-time values. Text, lists and records are shared and copied only when modified.

use std::cell::RefCell;
use std::fmt;
use std::rc::{Rc, Weak};

/// Elements of a list or fields of a record.
///
/// Dropping and comparing are iterative so that very deep values cannot overflow the stack.
#[derive(Debug, Clone, Default)]
pub struct Items(pub Vec<Value>);

impl Drop for Items {
    fn drop(&mut self) {
        release(std::mem::take(&mut self.0));
    }
}

/// Objects whose last reference is gone and whose `drop` still has to run.
pub(crate) type Dead = Rc<RefCell<Vec<(u32, Vec<Value>)>>>;

/// An instance of a `ref type`.
pub struct Object {
    pub(crate) class: u32,
    pub(crate) fields: RefCell<Vec<Value>>,
    /// Set while the class has a `drop` that has not run for this object.
    pub(crate) dead: Option<Dead>,
}

impl fmt::Debug for Object {
    // Fields are left out: objects may refer to each other.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Object(class {})", self.class)
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        let fields = std::mem::take(self.fields.get_mut());
        match self.dead.take() {
            Some(dead) => dead.borrow_mut().push((self.class, fields)),
            None => release(fields),
        }
    }
}

/// Drops values one level at a time.
fn release(mut pending: Vec<Value>) {
    while let Some(value) = pending.pop() {
        match value {
            Value::List(rc) | Value::Record(rc) => {
                if let Some(mut inner) = Rc::into_inner(rc) {
                    pending.append(&mut inner.0);
                }
            }
            Value::Object(rc) => {
                if let Some(mut object) = Rc::into_inner(rc)
                    && object.dead.is_none()
                {
                    pending.append(object.fields.get_mut());
                }
            }
            _ => {}
        }
    }
}

/// A value held in a register.
#[derive(Debug, Clone, Default)]
pub enum Value {
    /// No value, and `none`.
    #[default]
    Unit,
    /// `Int`
    Int(i64),
    /// `Float`
    Float(f64),
    /// `Bool`
    Bool(bool),
    /// `Text`
    Text(Rc<str>),
    /// `List[T]`
    List(Rc<Items>),
    /// A `type` value.
    Record(Rc<Items>),
    /// An `enum` case, by position.
    Case(u32),
    /// A `ref type` object, shared.
    Object(Rc<Object>),
    /// A `weak` reference to an object.
    Weak(Weak<Object>),
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        let mut pending = vec![(self, other)];
        while let Some(pair) = pending.pop() {
            match pair {
                (Self::Unit, Self::Unit) => {}
                (Self::Int(a), Self::Int(b)) if a == b => {}
                (Self::Float(a), Self::Float(b)) if a == b => {}
                (Self::Bool(a), Self::Bool(b)) if a == b => {}
                (Self::Text(a), Self::Text(b)) if a == b => {}
                (Self::Case(a), Self::Case(b)) if a == b => {}
                // Objects have identity.
                (Self::Object(a), Self::Object(b)) if Rc::ptr_eq(a, b) => {}
                (Self::Weak(a), Self::Weak(b)) if a.ptr_eq(b) => {}
                (Self::List(a), Self::List(b)) | (Self::Record(a), Self::Record(b))
                    if a.0.len() == b.0.len() =>
                {
                    pending.extend(a.0.iter().zip(&b.0));
                }
                _ => return false,
            }
        }
        true
    }
}
