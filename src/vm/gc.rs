//! Cycle collector for the VM's shared values.
//!
//! This first stage is deliberately non-moving and FFI-safe: it keeps the
//! existing `Rc` representation and only breaks reference cycles by clearing
//! the children of unreachable tracked nodes. A later stage can replace this
//! with an arena/mark-sweep or a Go-style concurrent collector.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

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
    shade_value(&Value::Vector(rc.clone()));
    NODES.with(|nodes| nodes.borrow_mut().push(node));
}

pub fn register_hash_table(rc: &Rc<RefCell<HashStore>>) {
    let node = GcNode::HashTable(rc.clone());
    shade_node(&node);
    shade_value(&Value::HashTable(rc.clone()));
    NODES.with(|nodes| nodes.borrow_mut().push(node));
}

pub fn register_struct(rc: &Rc<RefCell<StructValue>>) {
    let node = GcNode::Struct(rc.clone());
    shade_node(&node);
    shade_value(&Value::Struct(rc.clone()));
    NODES.with(|nodes| nodes.borrow_mut().push(node));
}

pub fn register_cell(rc: &Rc<RefCell<Value>>) {
    let node = GcNode::Cell(rc.clone());
    shade_node(&node);
    shade_cell(rc);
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
        Value::Values(items) => {
            let address = Rc::as_ptr(items) as usize;
            if !marked.insert(address) {
                return;
            }
            for item in items.iter() {
                trace_value(item, marked);
            }
        }
        Value::Bytes(_) | Value::Port(_) | Value::InputPort(_) | Value::FileOutputPort(_) => {}
        Value::Nil
        | Value::Number(_)
        | Value::Rational(_, _)
        | Value::Float(_)
        | Value::Complex(_, _)
        | Value::BigInt(_)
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
pub fn shade_cell(cell: &Rc<RefCell<Value>>) {
    let graph = BACKGROUND_GRAPH.with(|slot| slot.borrow().clone());
    if let Some(graph) = graph {
        graph.lock().unwrap().add_cell(cell);
    }
}

pub fn shade_value(value: &Value) {
    MARK.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.worklist.push(value.clone());
        }
    });
    let graph = BACKGROUND_GRAPH.with(|slot| slot.borrow().clone());
    if let Some(graph) = graph {
        graph.lock().unwrap().add_value(value);
    }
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

struct GraphBuilder {
    index: HashMap<usize, usize>,
    addresses: Vec<usize>,
    adjacency: Vec<Vec<usize>>,
}

impl GraphBuilder {
    fn new() -> Self {
        GraphBuilder {
            index: HashMap::new(),
            addresses: Vec::new(),
            adjacency: Vec::new(),
        }
    }

    fn node(&mut self, address: usize) -> Option<usize> {
        if let Some(&index) = self.index.get(&address) {
            return Some(index);
        }
        let index = self.adjacency.len();
        self.addresses.push(address);
        self.adjacency.push(Vec::new());
        self.index.insert(address, index);
        Some(index)
    }

    fn add_cell(&mut self, cell: &Rc<RefCell<Value>>) -> usize {
        let address = Rc::as_ptr(cell) as usize;
        let index = self.node(address).unwrap();
        if self.adjacency[index].is_empty() {
            let value = cell.borrow().clone();
            if let Some(child) = self.add_value(&value) {
                self.adjacency[index].push(child);
            }
        }
        index
    }

    fn add_value(&mut self, value: &Value) -> Option<usize> {
        match value {
            Value::Cons(pair) => {
                let address = Rc::as_ptr(pair) as usize;
                let index = self.node(address)?;
                if self.adjacency[index].is_empty() {
                    let mut children = Vec::new();
                    if let Some(child) = self.add_value(&pair.0) {
                        children.push(child);
                    }
                    if let Some(child) = self.add_value(&pair.1) {
                        children.push(child);
                    }
                    self.adjacency[index] = children;
                }
                Some(index)
            }
            Value::Values(items) => {
                let address = Rc::as_ptr(items) as usize;
                let index = self.node(address)?;
                if self.adjacency[index].is_empty() {
                    let mut children = Vec::new();
                    for item in items.iter() {
                        if let Some(child) = self.add_value(item) {
                            children.push(child);
                        }
                    }
                    self.adjacency[index] = children;
                }
                Some(index)
            }
            Value::Vector(items) => {
                let address = Rc::as_ptr(items) as usize;
                let index = self.node(address)?;
                if self.adjacency[index].is_empty() {
                    let mut children = Vec::new();
                    for item in items.borrow().iter() {
                        if let Some(child) = self.add_value(item) {
                            children.push(child);
                        }
                    }
                    self.adjacency[index] = children;
                }
                Some(index)
            }
            Value::HashTable(table) => {
                let address = Rc::as_ptr(table) as usize;
                let index = self.node(address)?;
                if self.adjacency[index].is_empty() {
                    let mut children = Vec::new();
                    for value in table.borrow().values() {
                        if let Some(child) = self.add_value(value) {
                            children.push(child);
                        }
                    }
                    self.adjacency[index] = children;
                }
                Some(index)
            }
            Value::Struct(record) => {
                let address = Rc::as_ptr(record) as usize;
                let index = self.node(address)?;
                if self.adjacency[index].is_empty() {
                    let mut children = Vec::new();
                    for field in record.borrow().fields.iter() {
                        if let Some(child) = self.add_value(field) {
                            children.push(child);
                        }
                    }
                    self.adjacency[index] = children;
                }
                Some(index)
            }
            Value::Closure(closure) => {
                let address = Rc::as_ptr(closure) as usize;
                let index = self.node(address)?;
                if self.adjacency[index].is_empty() {
                    let mut children = Vec::new();
                    for cell in &closure.upvalues {
                        children.push(self.add_cell(cell));
                    }
                    for value in &closure.func.const_pool {
                        if let Some(child) = self.add_value(value) {
                            children.push(child);
                        }
                    }
                    self.adjacency[index] = children;
                }
                Some(index)
            }
            _ => None,
        }
    }
}

struct Graph {
    adjacency: Arc<Vec<Vec<usize>>>,
    addresses: Vec<usize>,
    roots: Vec<usize>,
}

fn build_graph(roots: &[Value]) -> Graph {
    let mut builder = GraphBuilder::new();
    let mut root_ids = Vec::new();
    for root in roots {
        if let Some(index) = builder.add_value(root) {
            root_ids.push(index);
        }
    }
    Graph {
        adjacency: Arc::new(builder.adjacency),
        addresses: builder.addresses,
        roots: root_ids,
    }
}

fn mark_graph(
    adjacency: Arc<Vec<Vec<usize>>>,
    roots: Arc<Vec<usize>>,
    marked: Arc<Vec<AtomicBool>>,
    thread_limit: usize,
) {
    let thread_count = thread_limit.max(1).min(roots.len().max(1));
    std::thread::scope(|scope| {
        for worker in 0..thread_count {
            let adjacency = adjacency.clone();
            let marked = marked.clone();
            let roots = roots.clone();
            scope.spawn(move || {
                let mut stack = Vec::new();
                for index in (worker..roots.len()).step_by(thread_count) {
                    let root = roots[index];
                    if !marked[root].swap(true, Ordering::AcqRel) {
                        stack.push(root);
                    }
                }
                while let Some(node) = stack.pop() {
                    for &child in &adjacency[node] {
                        if !marked[child].swap(true, Ordering::AcqRel) {
                            stack.push(child);
                        }
                    }
                }
            });
        }
    });
}

fn marked_addresses(marked: &[AtomicBool], addresses: &[usize]) -> HashSet<usize> {
    marked
        .iter()
        .enumerate()
        .filter(|(_, flag)| flag.load(Ordering::Acquire))
        .map(|(index, _)| addresses[index])
        .collect()
}

/// Stop-the-world parallel marking over a graph snapshot.
pub fn collect_parallel(roots: &[Value], thread_limit: usize) -> usize {
    let graph = build_graph(roots);
    let nodes = graph.adjacency.len();
    let marked: Arc<Vec<AtomicBool>> =
        Arc::new((0..nodes).map(|_| AtomicBool::new(false)).collect());
    mark_graph(
        graph.adjacency.clone(),
        Arc::new(graph.roots.clone()),
        marked.clone(),
        thread_limit,
    );
    sweep(&marked_addresses(&marked, &graph.addresses))
}

struct SharedNode {
    address: usize,
    children: Vec<usize>,
    marked: bool,
    queued: bool,
}

struct SharedGraph {
    nodes: Vec<SharedNode>,
    index: HashMap<usize, usize>,
    worklist: Vec<usize>,
    stop: bool,
}

impl SharedGraph {
    fn from_snapshot(snapshot: Graph) -> Self {
        let mut nodes = Vec::with_capacity(snapshot.addresses.len());
        for (index, address) in snapshot.addresses.iter().enumerate() {
            nodes.push(SharedNode {
                address: *address,
                children: snapshot.adjacency[index].clone(),
                marked: false,
                queued: false,
            });
        }
        let mut graph = SharedGraph {
            nodes,
            index: snapshot
                .addresses
                .iter()
                .enumerate()
                .map(|(index, address)| (*address, index))
                .collect(),
            worklist: Vec::new(),
            stop: false,
        };
        for root in snapshot.roots {
            graph.enqueue(root);
        }
        graph
    }

    fn enqueue(&mut self, index: usize) {
        if index >= self.nodes.len() {
            return;
        }
        let node = &mut self.nodes[index];
        if !node.marked && !node.queued {
            node.queued = true;
            self.worklist.push(index);
        }
    }

    fn add_cell(&mut self, cell: &Rc<RefCell<Value>>) -> usize {
        let address = Rc::as_ptr(cell) as usize;
        if let Some(&index) = self.index.get(&address) {
            self.enqueue(index);
            return index;
        }
        let index = self.nodes.len();
        self.nodes.push(SharedNode {
            address,
            children: Vec::new(),
            marked: false,
            queued: false,
        });
        self.index.insert(address, index);
        let value = cell.borrow().clone();
        if let Some(child) = self.add_value(&value) {
            self.nodes[index].children.push(child);
        }
        self.enqueue(index);
        index
    }

    fn add_value(&mut self, value: &Value) -> Option<usize> {
        match value {
            Value::Cons(pair) => {
                let address = Rc::as_ptr(pair) as usize;
                if let Some(&index) = self.index.get(&address) {
                    self.enqueue(index);
                    return Some(index);
                }
                let index = self.nodes.len();
                self.nodes.push(SharedNode {
                    address,
                    children: Vec::new(),
                    marked: false,
                    queued: false,
                });
                self.index.insert(address, index);
                let mut children = Vec::new();
                if let Some(child) = self.add_value(&pair.0) {
                    children.push(child);
                }
                if let Some(child) = self.add_value(&pair.1) {
                    children.push(child);
                }
                self.nodes[index].children = children;
                self.enqueue(index);
                Some(index)
            }
            Value::Values(items) => {
                let address = Rc::as_ptr(items) as usize;
                if let Some(&index) = self.index.get(&address) {
                    self.enqueue(index);
                    return Some(index);
                }
                let index = self.nodes.len();
                self.nodes.push(SharedNode {
                    address,
                    children: Vec::new(),
                    marked: false,
                    queued: false,
                });
                self.index.insert(address, index);
                let mut children = Vec::new();
                for item in items.iter() {
                    if let Some(child) = self.add_value(item) {
                        children.push(child);
                    }
                }
                self.nodes[index].children = children;
                self.enqueue(index);
                Some(index)
            }
            Value::Vector(items) => {
                let address = Rc::as_ptr(items) as usize;
                if let Some(&index) = self.index.get(&address) {
                    self.enqueue(index);
                    return Some(index);
                }
                let index = self.nodes.len();
                self.nodes.push(SharedNode {
                    address,
                    children: Vec::new(),
                    marked: false,
                    queued: false,
                });
                self.index.insert(address, index);
                let mut children = Vec::new();
                for item in items.borrow().iter() {
                    if let Some(child) = self.add_value(item) {
                        children.push(child);
                    }
                }
                self.nodes[index].children = children;
                self.enqueue(index);
                Some(index)
            }
            Value::HashTable(table) => {
                let address = Rc::as_ptr(table) as usize;
                if let Some(&index) = self.index.get(&address) {
                    self.enqueue(index);
                    return Some(index);
                }
                let index = self.nodes.len();
                self.nodes.push(SharedNode {
                    address,
                    children: Vec::new(),
                    marked: false,
                    queued: false,
                });
                self.index.insert(address, index);
                let mut children = Vec::new();
                for value in table.borrow().values() {
                    if let Some(child) = self.add_value(value) {
                        children.push(child);
                    }
                }
                self.nodes[index].children = children;
                self.enqueue(index);
                Some(index)
            }
            Value::Struct(record) => {
                let address = Rc::as_ptr(record) as usize;
                if let Some(&index) = self.index.get(&address) {
                    self.enqueue(index);
                    return Some(index);
                }
                let index = self.nodes.len();
                self.nodes.push(SharedNode {
                    address,
                    children: Vec::new(),
                    marked: false,
                    queued: false,
                });
                self.index.insert(address, index);
                let mut children = Vec::new();
                for field in record.borrow().fields.iter() {
                    if let Some(child) = self.add_value(field) {
                        children.push(child);
                    }
                }
                self.nodes[index].children = children;
                self.enqueue(index);
                Some(index)
            }
            Value::Closure(closure) => {
                let address = Rc::as_ptr(closure) as usize;
                if let Some(&index) = self.index.get(&address) {
                    self.enqueue(index);
                    return Some(index);
                }
                let index = self.nodes.len();
                self.nodes.push(SharedNode {
                    address,
                    children: Vec::new(),
                    marked: false,
                    queued: false,
                });
                self.index.insert(address, index);
                let mut children = Vec::new();
                for cell in &closure.upvalues {
                    children.push(self.add_cell(cell));
                }
                for value in &closure.func.const_pool {
                    if let Some(child) = self.add_value(value) {
                        children.push(child);
                    }
                }
                self.nodes[index].children = children;
                self.enqueue(index);
                Some(index)
            }
            _ => None,
        }
    }

    fn marked_addresses(&self) -> HashSet<usize> {
        self.nodes
            .iter()
            .filter(|node| node.marked)
            .map(|node| node.address)
            .collect()
    }
}

struct BackgroundState {
    handle: JoinHandle<()>,
    graph: Arc<Mutex<SharedGraph>>,
    condvar: Arc<Condvar>,
}

thread_local! {
    static BACKGROUND: RefCell<Option<BackgroundState>> = RefCell::new(None);
    static BACKGROUND_GRAPH: RefCell<Option<Arc<Mutex<SharedGraph>>>> = RefCell::new(None);
}

fn background_mark(graph: Arc<Mutex<SharedGraph>>, condvar: Arc<Condvar>) {
    loop {
        let mut guard = graph.lock().unwrap();
        let node = loop {
            if let Some(node) = guard.worklist.pop() {
                break Some(node);
            }
            if guard.stop {
                break None;
            }
            guard = condvar.wait(guard).unwrap();
        };
        let Some(node) = node else {
            return;
        };
        let children = guard.nodes[node].children.clone();
        guard.nodes[node].marked = true;
        guard.nodes[node].queued = false;
        for child in children {
            guard.enqueue(child);
        }
    }
}

fn join_background() {
    let state = BACKGROUND.with(|slot| slot.borrow_mut().take());
    if let Some(state) = state {
        BACKGROUND_GRAPH.with(|slot| slot.borrow_mut().take());
        {
            let mut graph = state.graph.lock().unwrap();
            graph.stop = true;
            state.condvar.notify_all();
        }
        let _ = state.handle.join();
    }
}

/// Starts a barrier-driven background marker. Mutator writes shade values into
/// the shared graph while the worker marks it; `finish_background` only joins
/// and sweeps, with no final remark.
pub fn start_background(roots: &[Value]) -> usize {
    join_background();
    let snapshot = build_graph(roots);
    let pending = snapshot.roots.len();
    let shared = SharedGraph::from_snapshot(snapshot);
    let graph = Arc::new(Mutex::new(shared));
    let condvar = Arc::new(Condvar::new());
    let handle = {
        let graph = graph.clone();
        let condvar = condvar.clone();
        std::thread::spawn(move || background_mark(graph, condvar))
    };
    BACKGROUND_GRAPH.with(|slot| *slot.borrow_mut() = Some(graph.clone()));
    BACKGROUND.with(|slot| {
        *slot.borrow_mut() = Some(BackgroundState {
            handle,
            graph,
            condvar,
        });
    });
    pending
}

pub fn finish_background(_roots: &[Value]) -> Option<usize> {
    let state = BACKGROUND.with(|slot| slot.borrow_mut().take())?;
    BACKGROUND_GRAPH.with(|slot| slot.borrow_mut().take());
    {
        let mut graph = state.graph.lock().unwrap();
        graph.stop = true;
        state.condvar.notify_all();
    }
    let _ = state.handle.join();
    let addresses = {
        let graph = state.graph.lock().unwrap();
        graph.marked_addresses()
    };
    Some(sweep(&addresses))
}
