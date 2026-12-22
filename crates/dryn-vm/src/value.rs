// SPDX-License-Identifier: Zlib

//! Run-time values. Text, lists and records are shared and copied only when modified.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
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

/// A key of a `Map`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    /// `Int`
    Int(i64),
    /// `Text`
    Text(Rc<str>),
    /// `Bool`
    Bool(bool),
    /// An `enum` case.
    Case(u32),
}

impl Key {
    pub(crate) fn of(value: &Value) -> Option<Self> {
        Some(match value {
            Value::Int(i) => Self::Int(*i),
            Value::Text(t) => Self::Text(Rc::clone(t)),
            Value::Bool(b) => Self::Bool(*b),
            Value::Case(c) => Self::Case(*c),
            _ => return None,
        })
    }

    pub(crate) fn value(&self) -> Value {
        match self {
            Self::Int(i) => Value::Int(*i),
            Self::Text(t) => Value::Text(Rc::clone(t)),
            Self::Bool(b) => Value::Bool(*b),
            Self::Case(c) => Value::Case(*c),
        }
    }
}

/// The entries of a `Map`, which remembers the order in which keys were added.
#[derive(Debug, Clone, Default)]
pub struct Dict {
    index: HashMap<Key, u64>,
    entries: BTreeMap<u64, (Key, Value)>,
    next: u64,
}

impl Dict {
    /// Number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn get(&self, key: &Key) -> Option<&Value> {
        let at = self.index.get(key)?;
        self.entries.get(at).map(|(_, v)| v)
    }

    /// The value of `key`, adding it with no value if missing.
    pub(crate) fn slot(&mut self, key: &Key) -> &mut Value {
        let next = &mut self.next;
        let at = *self.index.entry(key.clone()).or_insert_with(|| {
            *next += 1;
            *next
        });
        &mut self
            .entries
            .entry(at)
            .or_insert_with(|| (key.clone(), Value::Unit))
            .1
    }

    pub(crate) fn remove(&mut self, key: &Key) -> Option<Value> {
        let at = self.index.remove(key)?;
        self.entries.remove(&at).map(|(_, v)| v)
    }

    /// Keys, oldest first.
    pub(crate) fn keys(&self) -> impl Iterator<Item = Value> {
        self.entries.values().map(|(k, _)| k.value())
    }

    fn take_values(&mut self, into: &mut Vec<Value>) {
        self.index.clear();
        into.extend(
            std::mem::take(&mut self.entries)
                .into_values()
                .map(|(_, v)| v),
        );
    }
}

impl Drop for Dict {
    fn drop(&mut self) {
        let mut pending = Vec::new();
        self.take_values(&mut pending);
        release(pending);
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
            Value::List(rc) | Value::Record(_, rc) => {
                if let Some(mut inner) = Rc::into_inner(rc) {
                    pending.append(&mut inner.0);
                }
            }
            Value::Map(rc) => {
                if let Some(mut inner) = Rc::into_inner(rc) {
                    inner.take_values(&mut pending);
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
    /// A value of a `type`, with its index into [`crate::Program::classes`], or of a `choice`,
    /// which has none.
    Record(Option<u32>, Rc<Items>),
    /// `Map[K, V]`
    Map(Rc<Dict>),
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
                // The order in which keys were added does not matter.
                (Self::Map(a), Self::Map(b)) if a.len() == b.len() => {
                    for (key, value) in a.entries.values() {
                        let Some(other) = b.get(key) else {
                            return false;
                        };
                        pending.push((value, other));
                    }
                }
                // Objects have identity.
                (Self::Object(a), Self::Object(b)) if Rc::ptr_eq(a, b) => {}
                (Self::Weak(a), Self::Weak(b)) if a.ptr_eq(b) => {}
                (Self::List(a), Self::List(b)) | (Self::Record(_, a), Self::Record(_, b))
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
