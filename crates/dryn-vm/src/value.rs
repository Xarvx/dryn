// SPDX-License-Identifier: Zlib

//! Run-time values. Text, lists and records are shared and copied only when modified.

use std::rc::Rc;

/// Elements of a list or fields of a record.
///
/// Dropping and comparing are iterative so that very deep values cannot overflow the stack.
#[derive(Debug, Clone, Default)]
pub struct Items(pub Vec<Value>);

impl Drop for Items {
    fn drop(&mut self) {
        let mut pending = std::mem::take(&mut self.0);
        while let Some(value) = pending.pop() {
            if let Value::List(rc) | Value::Record(rc) = value
                && let Some(mut inner) = Rc::into_inner(rc)
            {
                pending.append(&mut inner.0);
            }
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
