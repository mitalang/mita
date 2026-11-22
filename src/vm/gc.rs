//! Cycle collector for the VM's shared values.
//!
//! This first stage is deliberately non-moving and FFI-safe: it keeps the
//! existing `Rc` representation and only breaks reference cycles by clearing
//! the children of unreachable tracked nodes. A later stage can replace this
//! with an arena/mark-sweep or a Go-style concurrent collector.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::vm::value::{HashKey, StructValue, Value};

type HashStore = HashMap<HashKey, Value>;

#[derive(Clone)]
enum GcNode {
    Vector(Rc<RefCell<Vec<Value>>>),
    HashTable(Rc<RefCell<HashStore>>),
    Struct(Rc<RefCell<StructValue>>),
    Cell(Rc<RefCell<Value>>),
}

impl GcNode {
    fn address(&self) -> usize {
        match self {
            GcNode::Vector(rc) => Rc::as_ptr(rc) as usize,
            GcNode::HashTable(rc) => Rc::as_ptr(rc) as usize,
            GcNode::Struct(rc) => Rc::as_ptr(rc) as usize,
            GcNode::Cell(rc) => Rc::as_ptr(rc) as usize,
        }
    }

    fn clear_children(&self) {
        match self {
            GcNode::Vector(rc) => rc.borrow_mut().clear(),
            GcNode::HashTable(rc) => rc.borrow_mut().clear(),
            GcNode::Struct(rc) => rc.borrow_mut().fields.clear(),
            GcNode::Cell(rc) => *rc.borrow_mut() = Value::Nil,
        }
    }
}

struct MarkState {
    marked: HashSet<usize>,
    worklist: Vec<Value>,
}

thread_local! {
    static NODES: RefCell<Vec<GcNode>> = RefCell::new(Vec::new());
    static MARK: RefCell<Option<MarkState>> = RefCell::new(None);
}

fn shade_node(node: &GcNode) {
    MARK.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.marked.insert(node.address());
            match node {
                GcNode::Vector(rc) => state.worklist.push(Value::Vector(rc.clone())),
                GcNode::HashTable(rc) => state.worklist.push(Value::HashTable(rc.clone())),
                GcNode::Struct(rc) => state.worklist.push(Value::Struct(rc.clone())),
                GcNode::Cell(_) => {}
            }
        }
    });
}

pub fn register_vector(rc: &Rc<RefCell<Vec<Value>>>) {
    let node = GcNode::Vector(rc.clone());
    shade_node(&node);
    NODES.with(|nodes| nodes.borrow_mut().push(node));
}

pub fn register_hash_table(rc: &Rc<RefCell<HashStore>>) {
    let node = GcNode::HashTable(rc.clone());
    shade_node(&node);
    NODES.with(|nodes| nodes.borrow_mut().push(node));
}

pub fn register_struct(rc: &Rc<RefCell<StructValue>>) {
    let node = GcNode::Struct(rc.clone());
    shade_node(&node);
    NODES.with(|nodes| nodes.borrow_mut().push(node));
}

pub fn register_cell(rc: &Rc<RefCell<Value>>) {
    let node = GcNode::Cell(rc.clone());
    shade_node(&node);
    NODES.with(|nodes| nodes.borrow_mut().push(node));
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

/// Returns the number of live tracked nodes.
pub fn tracked_count() -> usize {
    NODES.with(|nodes| nodes.borrow().len())
}

/// Shade a value written while incremental marking is active.
pub fn shade_value(value: &Value) {
    MARK.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.worklist.push(value.clone());
        }
    });
}

pub fn start_marking(roots: &[Value]) -> usize {
    let worklist = roots.to_vec();
    let pending = worklist.len();
    MARK.with(|slot| {
        *slot.borrow_mut() = Some(MarkState {
            marked: HashSet::new(),
            worklist,
        });
    });
    pending
}

pub fn mark_step(limit: usize) -> usize {
    MARK.with(|slot| {
        let mut guard = slot.borrow_mut();
        let Some(state) = guard.as_mut() else {
            return 0;
        };
        for _ in 0..limit {
            let Some(value) = state.worklist.pop() else {
                break;
            };
            trace_value(&value, &mut state.marked);
        }
        state.worklist.len()
    })
}

pub fn finish_marking() -> usize {
    let state = MARK.with(|slot| slot.borrow_mut().take());
    let Some(state) = state else {
        return 0;
    };
    let mut marked = state.marked;
    let mut worklist = state.worklist;
    while let Some(value) = worklist.pop() {
        trace_value(&value, &mut marked);
    }
    sweep(&marked)
}

fn sweep(marked: &HashSet<usize>) -> usize {
    let nodes = NODES.with(|nodes| nodes.borrow().clone());
    let mut collected = 0usize;
    for node in &nodes {
        if !marked.contains(&node.address()) {
            node.clear_children();
            collected += 1;
        }
    }
    NODES.with(|nodes| {
        nodes
            .borrow_mut()
            .retain(|node| marked.contains(&node.address()));
    });
    collected
}

/// Arena mark-sweep: clears children of unreachable tracked nodes and removes
/// them from the arena. Returns the number of collected nodes.
pub fn collect_cycles(roots: &[Value]) -> usize {
    let mut marked = HashSet::new();
    for root in roots {
        trace_value(root, &mut marked);
    }

    sweep(&marked)
}
