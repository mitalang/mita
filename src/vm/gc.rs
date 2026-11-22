//! Cycle collector for the VM's shared values.
//!
//! This first stage is deliberately non-moving and FFI-safe: it keeps the
//! existing `Rc` representation and only breaks reference cycles by clearing
//! the children of unreachable tracked nodes. A later stage can replace this
//! with an arena/mark-sweep or a Go-style concurrent collector.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};

use crate::vm::value::{HashKey, StructValue, Value};

type HashStore = HashMap<HashKey, Value>;

#[derive(Clone)]
enum GcNode {
    Vector(Weak<RefCell<Vec<Value>>>),
    HashTable(Weak<RefCell<HashStore>>),
    Struct(Weak<RefCell<StructValue>>),
    Cell(Weak<RefCell<Value>>),
}

impl GcNode {
    fn is_alive(&self) -> bool {
        match self {
            GcNode::Vector(weak) => weak.strong_count() > 0,
            GcNode::HashTable(weak) => weak.strong_count() > 0,
            GcNode::Struct(weak) => weak.strong_count() > 0,
            GcNode::Cell(weak) => weak.strong_count() > 0,
        }
    }
}

thread_local! {
    static NODES: RefCell<Vec<GcNode>> = RefCell::new(Vec::new());
}

pub fn register_vector(rc: &Rc<RefCell<Vec<Value>>>) {
    NODES.with(|nodes| {
        nodes.borrow_mut().push(GcNode::Vector(Rc::downgrade(rc)));
    });
}

pub fn register_hash_table(rc: &Rc<RefCell<HashStore>>) {
    NODES.with(|nodes| {
        nodes.borrow_mut().push(GcNode::HashTable(Rc::downgrade(rc)));
    });
}

pub fn register_struct(rc: &Rc<RefCell<StructValue>>) {
    NODES.with(|nodes| {
        nodes.borrow_mut().push(GcNode::Struct(Rc::downgrade(rc)));
    });
}

pub fn register_cell(rc: &Rc<RefCell<Value>>) {
    NODES.with(|nodes| {
        nodes.borrow_mut().push(GcNode::Cell(Rc::downgrade(rc)));
    });
}

fn trace_cell(cell: &Rc<RefCell<Value>>, marked: &mut HashSet<usize>) {
    let address = Rc::as_ptr(cell) as usize;
    if !marked.insert(address) {
        return;
    }
    let value = cell.borrow().clone();
    trace_value(&value, marked);
}

fn trace_value(value: &Value, marked: &mut HashSet<usize>) {
    match value {
        Value::Cons(pair) => {
            trace_value(&pair.0, marked);
            trace_value(&pair.1, marked);
        }
        Value::Vector(items) => {
            let address = Rc::as_ptr(items) as usize;
            if !marked.insert(address) {
                return;
            }
            for item in items.borrow().iter() {
                trace_value(item, marked);
            }
        }
        Value::HashTable(table) => {
            let address = Rc::as_ptr(table) as usize;
            if !marked.insert(address) {
                return;
            }
            for value in table.borrow().values() {
                trace_value(value, marked);
            }
        }
        Value::Struct(record) => {
            let address = Rc::as_ptr(record) as usize;
            if !marked.insert(address) {
                return;
            }
            for field in record.borrow().fields.iter() {
                trace_value(field, marked);
            }
        }
        Value::Closure(closure) => {
            let address = Rc::as_ptr(closure) as usize;
            if !marked.insert(address) {
                return;
            }
            for cell in &closure.upvalues {
                trace_cell(cell, marked);
            }
            for value in &closure.func.const_pool {
                trace_value(value, marked);
            }
        }
        Value::Bytes(_) | Value::Port(_) | Value::InputPort(_) | Value::FileOutputPort(_) => {}
        Value::Nil
        | Value::Number(_)
        | Value::Float(_)
        | Value::Char(_)
        | Value::Bool(_)
        | Value::String(_)
        | Value::Symbol(_)
        | Value::Builtin(_) => {}
    }
}

fn cleanup() {
    NODES.with(|nodes| {
        nodes.borrow_mut().retain(GcNode::is_alive);
    });
}

/// Returns the number of live tracked nodes.
pub fn tracked_count() -> usize {
    cleanup();
    NODES.with(|nodes| nodes.borrow().len())
}

/// Clears the children of tracked nodes that are not reachable from `roots`.
/// Returns the number of nodes whose children were cleared.
pub fn collect_cycles(roots: &[Value]) -> usize {
    let mut marked = HashSet::new();
    for root in roots {
        trace_value(root, &mut marked);
    }

    let nodes = NODES.with(|nodes| nodes.borrow().clone());
    let mut cleared = 0usize;
    for node in &nodes {
        match node {
            GcNode::Vector(weak) => {
                if let Some(items) = weak.upgrade() {
                    if !marked.contains(&(Rc::as_ptr(&items) as usize)) {
                        items.borrow_mut().clear();
                        cleared += 1;
                    }
                }
            }
            GcNode::HashTable(weak) => {
                if let Some(table) = weak.upgrade() {
                    if !marked.contains(&(Rc::as_ptr(&table) as usize)) {
                        table.borrow_mut().clear();
                        cleared += 1;
                    }
                }
            }
            GcNode::Struct(weak) => {
                if let Some(record) = weak.upgrade() {
                    if !marked.contains(&(Rc::as_ptr(&record) as usize)) {
                        record.borrow_mut().fields.clear();
                        cleared += 1;
                    }
                }
            }
            GcNode::Cell(weak) => {
                if let Some(cell) = weak.upgrade() {
                    if !marked.contains(&(Rc::as_ptr(&cell) as usize)) {
                        *cell.borrow_mut() = Value::Nil;
                        cleared += 1;
                    }
                }
            }
        }
    }
    cleanup();
    cleared
}
