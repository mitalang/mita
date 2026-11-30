use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use crate::elementary::Error;
use crate::vm::error::{
    clear_raise_value, raise_value, runtime_error, set_raise_value, take_raise_value,
    MitaRaise, RuntimeError,
};
use crate::vm::value::{
    int_add, numeric_add, numeric_cmp, numeric_div, numeric_mul, numeric_rem, numeric_sub,
    Closure, UpvalueDesc, Value,
};
use crate::vm::isa::*;

pub enum Socket {
    Listener(std::net::TcpListener),
    Stream(std::net::TcpStream),
    TlsListener(crate::vm::tls::Listener),
    TlsStream(crate::vm::tls::Stream),
}

pub struct DebugInfo {
    pub function: String,
    pub file: String,
    pub pc: usize,
    pub line: usize,
    pub col: usize,
    pub instruction: String,
    pub stack: String,
    pub registers: Vec<(u8, String)>,
    pub cells: Vec<(usize, String)>,
}

pub trait DebugHook {
    /// Return true when execution should pause before this instruction.
    fn should_pause(&mut self, function: &str, file: &str, pc: usize, line: usize) -> bool;
    /// Called after `should_pause` returns true. The hook owns the command
    /// loop and may update its breakpoint/step state.
    fn on_pause(&mut self, info: &DebugInfo);
}

pub struct VM {
    regs: [Value; 64],
    stack: Vec<Value>,
    frames: Vec<CallFrame>,
    globals: HashMap<String, Value>,
    builtins: Vec<fn(&mut VM, &[Value]) -> Value>,
    libraries: HashMap<String, libloading::Library>,
    pub sockets: HashMap<i64, Socket>,
    next_fd: i64,
    pub script_args: Vec<String>,
    pub trace_calls: bool,
    pub sandboxed: bool,
    pub profile: bool,
    profile_counts: HashMap<String, u64>,
    builtin_names: Vec<String>,
    pub debug: Option<Box<dyn DebugHook>>,
}

struct CallFrame {
    closure: Rc<Closure>,
    return_pc: usize,
    saved_regs: Vec<Value>,
    result_reg: u8,
    pc: usize,
    cells: Vec<Rc<RefCell<Value>>>,
}

impl VM {
    pub fn new() -> Self {
        VM {
            regs: std::array::from_fn(|_| Value::Nil),
            stack: Vec::new(),
            frames: Vec::new(),
            globals: HashMap::new(),
            builtins: Vec::new(),
            libraries: HashMap::new(),
            sockets: HashMap::new(),
            next_fd: 3,
            script_args: Vec::new(),
            trace_calls: false,
            sandboxed: false,
            profile: false,
            profile_counts: HashMap::new(),
            builtin_names: Vec::new(),
            debug: None,
        }
    }

    pub fn alloc_fd(&mut self) -> i64 {
        let fd = self.next_fd;
        self.next_fd += 1;
        fd
    }

    pub fn get_library(&mut self, path: &str) -> Option<&libloading::Library> {
        if !self.libraries.contains_key(path) {
            match unsafe { libloading::Library::new(path) } {
                Ok(lib) => {
                    self.libraries.insert(path.to_string(), lib);
                }
                Err(e) => {
                    runtime_error("ffi", format!("mite: failed to load library '{}': {}", path, e));
                }
            }
        }
        self.libraries.get(path)
    }

    pub fn register_builtin(&mut self, name: &str, f: fn(&mut VM, &[Value]) -> Value) {
        let idx = self.builtins.len() as u16;
        self.builtins.push(f);
        self.builtin_names.push(name.to_string());
        self.globals.insert(name.to_string(), Value::Builtin(idx));
    }

    /// Calls a runtime function value from a builtin. The callee runs with an
    /// isolated frame stack, then the caller's frames/registers/stack are
    /// restored. Globals and captured cells remain shared.
    pub fn call_value(&mut self, func: Value, args: Vec<Value>) -> Value {
        if args.len() > 54 {
            runtime_error(
                "arity",
                format!("call: at most 54 arguments fit in the register file, got {}", args.len()),
            );
        }
        match func {
            Value::Builtin(idx) => self.invoke_builtin(idx as usize, &args),
            Value::Symbol(name) => {
                let global = self.globals.get(&*name).cloned().unwrap_or_else(|| {
                    runtime_error(
                        "undefined-function",
                        format!("undefined function: {}", name),
                    )
                });
                self.call_value(global, args)
            }
            Value::Closure(closure) => {
                check_arity(&closure, args.len());
                self.profile_enter(&closure.func.name);
                let caller_frames = std::mem::take(&mut self.frames);
                let saved_regs = self.regs.clone();
                let saved_stack = self.stack.clone();

                for (i, arg) in args.iter().enumerate() {
                    self.regs[X10 as usize + i] = arg.clone();
                }
                self.fill_missing_optionals(&closure, args.len());
                if closure.func.variadic {
                    let fixed = closure.func.num_fixed as usize;
                    let mut list = Value::Nil;
                    for i in (fixed..args.len()).rev() {
                        list = Value::Cons(Rc::new((self.regs[X10 as usize + i].clone(), list)));
                    }
                    self.regs[X10 as usize + fixed] = list;
                }

                let result = catch_unwind(AssertUnwindSafe(|| self.run(closure)));
                self.frames = caller_frames;
                self.regs = saved_regs;
                self.stack = saved_stack;
                match result {
                    Ok(value) => value,
                    Err(payload) => std::panic::resume_unwind(payload),
                }
            }
            other => runtime_error(
                "type",
                format!("call: expected function, got {}", other.type_name()),
            ),
        }
    }

    fn gc_roots(&self) -> Vec<Value> {
        let mut roots = Vec::new();
        roots.extend(self.regs.iter().cloned());
        roots.extend(self.stack.iter().cloned());
        roots.extend(self.globals.values().cloned());
        for frame in &self.frames {
            roots.extend(frame.saved_regs.iter().cloned());
            for cell in &frame.cells {
                roots.push(cell.borrow().clone());
            }
            roots.extend(frame.closure.upvalues.iter().map(|cell| cell.borrow().clone()));
            roots.extend(frame.closure.func.const_pool.iter().cloned());
        }
        roots
    }

    pub fn gc(&mut self) -> usize {
        let roots = self.gc_roots();
        let _ = crate::vm::gc::finish_background(&roots);
        crate::vm::gc::finish_marking();
        crate::vm::gc::collect_cycles(&roots)
    }

    pub fn gc_start(&self) -> usize {
        crate::vm::gc::start_marking(&self.gc_roots())
    }

    pub fn gc_step(&self, limit: usize) -> usize {
        crate::vm::gc::mark_step(limit)
    }

    pub fn gc_finish(&mut self) -> usize {
        let roots = self.gc_roots();
        if let Some(collected) = crate::vm::gc::finish_background(&roots) {
            return collected;
        }
        crate::vm::gc::finish_marking()
    }

    pub fn gc_background_start(&self) -> usize {
        crate::vm::gc::start_background(&self.gc_roots())
    }

    pub fn gc_parallel(&mut self, threads: usize) -> usize {
        let roots = self.gc_roots();
        let _ = crate::vm::gc::finish_background(&roots);
        crate::vm::gc::finish_marking();
        crate::vm::gc::collect_parallel(&roots, threads)
    }

    pub fn gc_count(&self) -> usize {
        crate::vm::gc::tracked_count()
    }

    pub fn profile_counts(&self) -> Vec<(String, u64)> {
        let mut counts: Vec<(String, u64)> = self
            .profile_counts
            .iter()
            .map(|(name, count)| (name.clone(), *count))
            .collect();
        counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        counts
    }

    fn profile_enter(&mut self, name: &str) {
        if self.profile {
            *self.profile_counts.entry(name.to_string()).or_insert(0) += 1;
        }
    }

    pub fn define_global(&mut self, name: &str, val: Value) {
        self.globals.insert(name.to_string(), val);
    }

    pub fn globals_snapshot(&self) -> HashMap<String, Value> {
        self.globals.clone()
    }

    pub fn run_with_args(&mut self, closure: Rc<Closure>, args: &[Value]) -> Value {
        for (i, arg) in args.iter().enumerate() {
            self.regs[X10 as usize + i] = arg.clone();
        }
        self.run(closure)
    }

    pub fn run_top(&mut self, closure: Rc<Closure>) -> Value {
        match catch_unwind(AssertUnwindSafe(|| self.run(closure))) {
            Ok(value) => value,
            Err(payload) => {
                if payload.is::<MitaRaise>() {
                    std::panic::resume_unwind(payload);
                }
                let trace = self.stack_trace();
                if let Some(error) = payload.downcast_ref::<RuntimeError>() {
                    std::panic::panic_any(Error(format!(
                        "{}: {}\n{}",
                        error.kind, error.message, trace
                    )));
                } else if let Some(error) = payload.downcast_ref::<Error>() {
                    std::panic::panic_any(Error(format!("{}\n{}", error.0, trace)));
                } else {
                    std::panic::resume_unwind(payload);
                }
            }
        }
    }

    pub fn stack_trace(&self) -> String {
        let mut trace = String::from("stack:");
        for frame in self.frames.iter().rev() {
            let span = frame
                .closure
                .func
                .spans
                .get(frame.pc)
                .copied()
                .unwrap_or((0, 0));
            if span.0 > 0 {
                trace.push_str(&format!(
                    "\n  in {} ({}:{})",
                    frame.closure.func.name, span.0, span.1
                ));
            } else {
                trace.push_str(&format!("\n  in {}", frame.closure.func.name));
            }
        }
        trace
    }

    pub fn stack_trace_with_files(&self) -> String {
        let mut trace = String::from("stack:");
        for frame in self.frames.iter().rev() {
            let span = frame
                .closure
                .func
                .spans
                .get(frame.pc)
                .copied()
                .unwrap_or((0, 0));
            let file = frame
                .closure
                .func
                .files
                .get(frame.pc)
                .map(|file| file.to_string())
                .unwrap_or_else(|| "<unknown>".to_string());
            if span.0 > 0 {
                trace.push_str(&format!(
                    "\n  in {} ({}:{}:{})",
                    frame.closure.func.name, file, span.0, span.1
                ));
            } else {
                trace.push_str(&format!("\n  in {} ({})", frame.closure.func.name, file));
            }
        }
        trace
    }

    pub fn run(&mut self, closure: Rc<Closure>) -> Value {
        self.frames.push(CallFrame {
            closure: closure.clone(),
            return_pc: 0,
            saved_regs: Vec::new(),
            result_reg: X10,
            pc: 0,
            cells: new_cells(closure.func.num_locals),
        });

        let mut pc: usize = 0;

        loop {
            if let Some(frame) = self.frames.last_mut() {
                frame.pc = pc;
            }
            let inst = self.frame().closure.func.bytecode[pc];
            if self.debug.is_some() {
                let (name, file, line) = {
                    let frame = self.frames.last().unwrap();
                    let span = frame
                        .closure
                        .func
                        .spans
                        .get(pc)
                        .copied()
                        .unwrap_or((0, 0));
                    let file = frame
                        .closure
                        .func
                        .files
                        .get(pc)
                        .map(|file| file.to_string())
                        .unwrap_or_else(|| "<unknown>".to_string());
                    (frame.closure.func.name.clone(), file, span.0)
                };
                let pause = self
                    .debug
                    .as_mut()
                    .unwrap()
                    .should_pause(&name, &file, pc, line);
                if pause {
                    let info = self.debug_info(pc, inst);
                    if let Some(debug) = self.debug.as_mut() {
                        debug.on_pause(&info);
                    }
                }
            }
            pc += 1;

            match decode_op(inst) {
                OP_NOP => {},
                OP_MV => {
                    let val = self.reg(decode_rs1(inst)).clone();
                    self.set_reg(decode_rd(inst), val);
                }
                OP_LI => {
                    let idx = decode_imm18(inst) as usize;
                    let val = self.frame().closure.func.const_pool[idx].clone();
                    self.set_reg(decode_rd(inst), val);
                }
                OP_ADD => {
                    let a = self.reg(decode_rs1(inst)).clone();
                    let b = self.reg(decode_rs2(inst)).clone();
                    self.set_reg(decode_rd(inst), numeric_add(&a, &b));
                }
                OP_SUB => {
                    let a = self.reg(decode_rs1(inst)).clone();
                    let b = self.reg(decode_rs2(inst)).clone();
                    self.set_reg(decode_rd(inst), numeric_sub(&a, &b));
                }
                OP_MUL => {
                    let a = self.reg(decode_rs1(inst)).clone();
                    let b = self.reg(decode_rs2(inst)).clone();
                    self.set_reg(decode_rd(inst), numeric_mul(&a, &b));
                }
                OP_DIV => {
                    let a = self.reg(decode_rs1(inst)).clone();
                    let b = self.reg(decode_rs2(inst)).clone();
                    self.set_reg(decode_rd(inst), numeric_div(&a, &b));
                }
                OP_REM => {
                    let a = self.reg(decode_rs1(inst)).clone();
                    let b = self.reg(decode_rs2(inst)).clone();
                    self.set_reg(decode_rd(inst), numeric_rem(&a, &b));
                }
                OP_ADDI => {
                    let a = self.reg(decode_rs1(inst)).as_number();
                    let b = decode_imm12(inst) as i64;
                    self.set_reg(decode_rd(inst), Value::Number(int_add(a, b)));
                }
                OP_SEQ => {
                    let a = self.reg(decode_rs1(inst));
                    let b = self.reg(decode_rs2(inst));
                    self.set_reg(decode_rd(inst), Value::Bool(values_equal(a, b)));
                }
                OP_SNE => {
                    let a = self.reg(decode_rs1(inst));
                    let b = self.reg(decode_rs2(inst));
                    self.set_reg(decode_rd(inst), Value::Bool(!values_equal(a, b)));
                }
                OP_SLT => {
                    let ord = numeric_cmp(&self.reg(decode_rs1(inst)).clone(), &self.reg(decode_rs2(inst)).clone());
                    self.set_reg(decode_rd(inst), Value::Bool(matches!(ord, Some(std::cmp::Ordering::Less))));
                }
                OP_SGT => {
                    let ord = numeric_cmp(&self.reg(decode_rs1(inst)).clone(), &self.reg(decode_rs2(inst)).clone());
                    self.set_reg(decode_rd(inst), Value::Bool(matches!(ord, Some(std::cmp::Ordering::Greater))));
                }
                OP_SLE => {
                    let ord = numeric_cmp(&self.reg(decode_rs1(inst)).clone(), &self.reg(decode_rs2(inst)).clone());
                    self.set_reg(decode_rd(inst), Value::Bool(matches!(ord, Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal))));
                }
                OP_SGE => {
                    let ord = numeric_cmp(&self.reg(decode_rs1(inst)).clone(), &self.reg(decode_rs2(inst)).clone());
                    self.set_reg(decode_rd(inst), Value::Bool(matches!(ord, Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal))));
                }
                OP_CONS => {
                    let car = self.reg(decode_rs1(inst)).clone();
                    let cdr = self.reg(decode_rs2(inst)).clone();
                    crate::vm::gc::shade_value(&car);
                    crate::vm::gc::shade_value(&cdr);
                    self.set_reg(decode_rd(inst), Value::Cons(Rc::new((car, cdr))));
                }
                OP_CAR => {
                    let val = self.reg(decode_rs1(inst));
                    let car = match val {
                        Value::Cons(pair) => pair.0.clone(),
                        Value::Nil => Value::Nil,
                        _ => runtime_error("type", format!("car: expected cons, got {:?}", val)),
                    };
                    self.set_reg(decode_rd(inst), car);
                }
                OP_CDR => {
                    let val = self.reg(decode_rs1(inst));
                    let cdr = match val {
                        Value::Cons(pair) => pair.1.clone(),
                        Value::Nil => Value::Nil,
                        _ => runtime_error("type", format!("cdr: expected cons, got {:?}", val)),
                    };
                    self.set_reg(decode_rd(inst), cdr);
                }
                OP_LW => {
                    let base = decode_rs1(inst);
                    let offset = decode_imm12(inst) as i64;
                    let idx = self.reg(base).as_number() + offset;
                    let val = self.stack[idx as usize].clone();
                    self.set_reg(decode_rd(inst), val);
                }
                OP_SW => {
                    let base = decode_rs1(inst);
                    let offset = decode_imm12(inst) as i64;
                    let idx = self.reg(base).as_number() + offset;
                    let val = self.reg(decode_rs2(inst)).clone();
                    let i = idx as usize;
                    if i >= self.stack.len() {
                        self.stack.resize(i + 1, Value::Nil);
                    }
                    self.stack[i] = val;
                }
                OP_BEQ => {
                    let a = self.reg(decode_b_rs1(inst));
                    let b = self.reg(decode_b_rs2(inst));
                    if values_equal(a, b) {
                        pc = (pc as i64 + decode_imm12(inst) as i64) as usize;
                    }
                }
                OP_BNE => {
                    let a = self.reg(decode_b_rs1(inst));
                    let b = self.reg(decode_b_rs2(inst));
                    if !values_equal(a, b) {
                        pc = (pc as i64 + decode_imm12(inst) as i64) as usize;
                    }
                }
                OP_BLT => {
                    let a = self.reg(decode_b_rs1(inst)).as_number();
                    let b = self.reg(decode_b_rs2(inst)).as_number();
                    if a < b {
                        pc = (pc as i64 + decode_imm12(inst) as i64) as usize;
                    }
                }
                OP_BGE => {
                    let a = self.reg(decode_b_rs1(inst)).as_number();
                    let b = self.reg(decode_b_rs2(inst)).as_number();
                    if a >= b {
                        pc = (pc as i64 + decode_imm12(inst) as i64) as usize;
                    }
                }
                OP_JAL => {
                    let ret_addr = pc;
                    pc = (pc as i64 + decode_imm18(inst) as i64) as usize;
                    self.set_reg(decode_rd(inst), Value::Number(ret_addr as i64));
                }
                OP_J => {
                    pc = (pc as i64 + decode_imm18(inst) as i64) as usize;
                }
                OP_CALL => {
                    let rd = decode_rd(inst);
                    let func_reg = decode_rs1(inst);
                    let argc = decode_funct3(inst) as usize;
                    let func_val = self.reg(func_reg).clone();
                    match func_val {
                        Value::Closure(closure) => {
                            self.enter_closure(closure, pc, rd, argc);
                            pc = 0;
                        }
                        Value::Builtin(idx) => {
                            let mut args = Vec::with_capacity(argc);
                            for i in 0..argc {
                                args.push(self.regs[X10 as usize + i].clone());
                            }
                            let result = self.invoke_builtin(idx as usize, &args);
                            self.set_reg(rd, result);
                        }
                        Value::Symbol(name) => {
                            if let Some(global) = self.globals.get(&*name).cloned() {
                                match global {
                                    Value::Closure(closure) => {
                                        self.enter_closure(closure, pc, rd, argc);
                                        pc = 0;
                                    }
                                    Value::Builtin(idx) => {
                                        let mut args = Vec::with_capacity(argc);
                                        for i in 0..argc {
                                            args.push(self.regs[X10 as usize + i].clone());
                                        }
                                        let result = self.invoke_builtin(idx as usize, &args);
                                        self.set_reg(rd, result);
                                    }
                                    _ => runtime_error("type", format!("call: global is not a function: {:?}", global)),
                                }
                            } else if let Some(result) =
                                crate::vm::builtins::lakucha_access(&name, &self.regs[X10 as usize])
                            {
                                self.set_reg(rd, result);
                            } else {
                                runtime_error("undefined-function", format!("undefined function: {}", name));
                            }
                        }
                        _ => runtime_error("type", format!("call: expected function, got {:?}", func_val)),
                    }
                }
                OP_TAIL => {
                    let func_reg = decode_rs1(inst);
                    let argc = decode_funct3(inst) as usize;
                    let func_val = self.reg(func_reg).clone();
                    let current_frame = self.frames.last().unwrap();
                    let return_pc = current_frame.return_pc;
                    let result_reg = current_frame.result_reg;
                    let saved_regs = current_frame.saved_regs.clone();

                    match func_val {
                        Value::Closure(closure) => {
                            check_arity(&closure, argc);
                            self.profile_enter(&closure.func.name);
                            self.trace_enter(&closure, argc);
                            self.fill_missing_optionals(&closure, argc);
                            if closure.func.variadic {
                                let fixed = closure.func.num_fixed as usize;
                                let mut list = Value::Nil;
                                for i in (fixed..argc).rev() {
                                    list = Value::Cons(Rc::new((self.regs[X10 as usize + i].clone(), list)));
                                }
                                self.regs[X10 as usize + fixed] = list;
                            }
                            let frame = self.frames.last_mut().unwrap();
                            frame.closure = closure;
                            frame.return_pc = return_pc;
                            frame.result_reg = result_reg;
                            frame.saved_regs = saved_regs;
                            frame.pc = 0;
                            frame.cells = new_cells(frame.closure.func.num_locals);
                            pc = 0;
                        }
                        Value::Builtin(idx) => {
                            let mut args = Vec::with_capacity(argc);
                            for i in 0..argc {
                                args.push(self.regs[X10 as usize + i].clone());
                            }
                            let result = self.invoke_builtin(idx as usize, &args);
                            self.trace_ret_current(&result);

                            // Pop current frame before restoring to caller's frame
                            self.frames.pop();

                            for (idx, saved) in saved_regs.iter().enumerate() {
                                self.regs[8 + idx] = saved.clone();
                            }

                            if !self.frames.is_empty() {
                                self.set_reg(result_reg, result.clone());
                            }

                            if self.frames.is_empty() {
                                return result;
                            }

                            pc = return_pc;
                        }
                        Value::Symbol(name) => {
                            if let Some(global) = self.globals.get(&*name).cloned() {
                                match global {
                                    Value::Closure(closure) => {
                                        check_arity(&closure, argc);
                                        self.profile_enter(&closure.func.name);
                                        self.trace_enter(&closure, argc);
                                        self.fill_missing_optionals(&closure, argc);
                                        if closure.func.variadic {
                                            let fixed = closure.func.num_fixed as usize;
                                            let mut list = Value::Nil;
                                            for i in (fixed..argc).rev() {
                                                list = Value::Cons(Rc::new((self.regs[X10 as usize + i].clone(), list)));
                                            }
                                            self.regs[X10 as usize + fixed] = list;
                                        }
                                        let frame = self.frames.last_mut().unwrap();
                                        frame.closure = closure;
                                        frame.return_pc = return_pc;
                                        frame.result_reg = result_reg;
                                        frame.saved_regs = saved_regs;
                                        frame.pc = 0;
                                        frame.cells = new_cells(frame.closure.func.num_locals);
                                        pc = 0;
                                    }
                                    Value::Builtin(idx) => {
                                        let mut args = Vec::with_capacity(argc);
                                        for i in 0..argc {
                                            args.push(self.regs[X10 as usize + i].clone());
                                        }
                                        let result = self.invoke_builtin(idx as usize, &args);
                                        self.trace_ret_current(&result);

                                        for (idx, saved) in saved_regs.iter().enumerate() {
                                            self.regs[8 + idx] = saved.clone();
                                        }

                                        self.set_reg(result_reg, result.clone());

                                        if self.frames.len() == 1 {
                                            self.frames.pop();
                                            return result;
                                        }

                                        self.frames.pop();
                                        pc = return_pc;
                                    }
                                    _ => runtime_error("type", format!("tail call: global is not a function: {:?}", global)),
                                }
                            } else if let Some(result) =
                                crate::vm::builtins::lakucha_access(&name, &self.regs[X10 as usize])
                            {
                                self.trace_ret_current(&result);
                                for (idx, saved) in saved_regs.iter().enumerate() {
                                    self.regs[8 + idx] = saved.clone();
                                }

                                self.set_reg(result_reg, result.clone());

                                if self.frames.len() == 1 {
                                    self.frames.pop();
                                    return result;
                                }

                                self.frames.pop();
                                pc = return_pc;
                            } else {
                                runtime_error("undefined-function", format!("undefined function: {}", name));
                            }
                        }
                        _ => runtime_error("type", format!("tail call: expected function, got {:?}", func_val)),
                    }
                }
                OP_RET => {
                    let val = self.reg(decode_rs1(inst)).clone();
                    if self.frames.len() == 1 {
                        self.frames.pop();
                        return val;
                    }
                    if self.trace_calls {
                        let name = self.frame().closure.func.name.clone();
                        self.trace_ret(&name, &val);
                    }
                    let frame = self.frames.pop().unwrap();
                    pc = frame.return_pc;
                    for (idx, saved) in frame.saved_regs.iter().enumerate() {
                        self.regs[8 + idx] = saved.clone();
                    }
                    self.set_reg(frame.result_reg, val);
                }
                OP_BUILTIN => {
                    let rd = decode_rd(inst);
                    let idx = decode_imm18(inst) as usize;
                    let argc = self.reg(X10).as_number() as usize;
                    let mut args = Vec::with_capacity(argc);
                    for i in 0..argc {
                        args.push(self.regs[X10 as usize + i].clone());
                    }
                    let result = self.invoke_builtin(idx as usize, &args);
                    self.set_reg(rd, result);
                }
                OP_SETGLOBAL => {
                    let name_idx = decode_imm18(inst) as usize;
                    let name = match &self.frame().closure.func.const_pool[name_idx] {
                        Value::String(s) | Value::Symbol(s) => s.to_string(),
                        _ => panic!("setglobal: expected symbol"),
                    };
                    if !self.globals.contains_key(&name) {
                        runtime_error("undefined-variable", format!("undefined variable: {}", name));
                    }
                    let val = self.reg(decode_rd(inst)).clone();
                    crate::vm::gc::shade_value(&val);
                    self.globals.insert(name, val);
                }
                OP_GETGLOBAL => {
                    let name_idx = decode_imm18(inst) as usize;
                    let name = match &self.frame().closure.func.const_pool[name_idx] {
                        Value::String(s) | Value::Symbol(s) => s.to_string(),
                        _ => panic!("getglobal: expected symbol"),
                    };
                    let val = self
                        .globals
                        .get(&name)
                        .cloned()
                        .unwrap_or_else(|| runtime_error("undefined-variable", format!("undefined variable: {}", name)));
                    self.set_reg(decode_rd(inst), val);
                }
                OP_DEFGLOBAL => {
                    let name_idx = decode_imm18(inst) as usize;
                    let name = match &self.frame().closure.func.const_pool[name_idx] {
                        Value::String(s) | Value::Symbol(s) => s.to_string(),
                        _ => panic!("defglobal: expected symbol"),
                    };
                    let val = self.reg(decode_rd(inst)).clone();
                    crate::vm::gc::shade_value(&val);
                    self.globals.insert(name, val);
                }
                OP_MAKE_CLOSURE => {
                    let idx = decode_imm18(inst) as usize;
                    let template = match &self.frame().closure.func.const_pool[idx] {
                        Value::Closure(closure) => closure.clone(),
                        _ => panic!("make_closure: expected closure template"),
                    };
                    let mut upvalues = Vec::with_capacity(template.func.upvalues.len());
                    for desc in &template.func.upvalues {
                        let cell = match desc {
                            UpvalueDesc::Local(slot) => {
                                self.frame().cells[*slot as usize].clone()
                            }
                            UpvalueDesc::Upvalue(i) => {
                                self.frame().closure.upvalues[*i as usize].clone()
                            }
                        };
                        upvalues.push(cell);
                    }
                    let closure = Value::Closure(Rc::new(Closure {
                        func: template.func.clone(),
                        upvalues,
                    }));
                    self.set_reg(decode_rd(inst), closure);
                }
                OP_GETUPVAL => {
                    let idx = decode_imm18(inst) as usize;
                    let val = self.frame().closure.upvalues[idx].borrow().clone();
                    self.set_reg(decode_rd(inst), val);
                }
                OP_SETUPVAL => {
                    let idx = decode_imm18(inst) as usize;
                    let val = self.reg(decode_rd(inst)).clone();
                    let cell = self.frame().closure.upvalues[idx].clone();
                    crate::vm::gc::shade_value(&val);
                    *cell.borrow_mut() = val;
                }
                OP_LOADCELL => {
                    let slot = decode_imm18(inst) as usize;
                    let val = self.frame().cells[slot].borrow().clone();
                    self.set_reg(decode_rd(inst), val);
                }
                OP_STORECELL => {
                    let slot = decode_imm18(inst) as usize;
                    let val = self.reg(decode_rd(inst)).clone();
                    let cell = self.frame().cells[slot].clone();
                    crate::vm::gc::shade_value(&val);
                    *cell.borrow_mut() = val;
                }
                OP_DROPCELL => {
                    let slot = decode_imm18(inst) as usize;
                    let fresh = Rc::new(RefCell::new(Value::Nil));
                    crate::vm::gc::register_cell(&fresh);
                    self.frames.last_mut().unwrap().cells[slot] = fresh;
                }
                OP_RAISE => {
                    let val = self.reg(decode_rs1(inst)).clone();
                    raise_value(val);
                }
                OP_GUARD => {
                    let handler = self.reg(decode_rs1(inst)).clone();
                    let body = self.reg(decode_rs2(inst)).clone();
                    let result = self.run_guarded(handler, body);
                    self.set_reg(decode_rd(inst), result);
                }
                OP_UNWIND_PROTECT => {
                    let body = self.reg(decode_rs1(inst)).clone();
                    let cleanup = self.reg(decode_rs2(inst)).clone();
                    let result = self.run_unwind_protect(body, cleanup);
                    self.set_reg(decode_rd(inst), result);
                }
                _ => panic!("unknown opcode: 0x{:02X} at pc={}", decode_op(inst), pc - 1),
            }
        }
    }

    fn debug_info(&self, pc: usize, inst: u32) -> DebugInfo {
        let frame = self.frames.last().unwrap();
        let func = &frame.closure.func;
        let span = func.spans.get(pc).copied().unwrap_or((0, 0));
        let mut registers = Vec::new();
        let start = X18.min(func.used_regs);
        for index in start..func.used_regs {
            registers.push((index, format!("{}", self.regs[index as usize])));
        }
        let mut cells = Vec::new();
        for (index, cell) in frame.cells.iter().enumerate() {
            cells.push((index, format!("{}", cell.borrow())));
        }
        let file = func
            .files
            .get(pc)
            .map(|file| file.to_string())
            .unwrap_or_else(|| "<unknown>".to_string());
        DebugInfo {
            function: func.name.clone(),
            file,
            pc,
            line: span.0,
            col: span.1,
            instruction: crate::vm::isa::disasm(inst, pc, &func.const_pool),
            stack: self.stack_trace_with_files(),
            registers,
            cells,
        }
    }

    fn expect_closure(value: Value, what: &str) -> Rc<Closure> {
        match value {
            Value::Closure(closure) => closure,
            other => runtime_error("type", format!("{} must be a closure, got {:?}", what, other)),
        }
    }

    fn run_guarded(&mut self, handler: Value, body: Value) -> Value {
        let body = Self::expect_closure(body, "guard body");
        let handler = Self::expect_closure(handler, "guard handler");
        if handler.func.variadic || handler.func.num_params != 1 {
            runtime_error("arity", "guard handler must take exactly one argument");
        }

        clear_raise_value();
        let caller_frames = std::mem::take(&mut self.frames);
        let saved_regs = self.regs.clone();
        let saved_stack = self.stack.clone();
        let body_result = catch_unwind(AssertUnwindSafe(|| self.run(body)));
        self.frames.clear();
        self.frames = caller_frames;
        self.regs = saved_regs;
        self.stack = saved_stack;

        match body_result {
            Ok(value) => value,
            Err(payload) => {
                let error = if payload.is::<MitaRaise>() {
                    take_raise_value().unwrap_or_else(|| error_value("raise", "uncaught raise"))
                } else if let Some(error) = payload.downcast_ref::<RuntimeError>() {
                    error_value(error.kind, &error.message)
                } else if let Some(error) = payload.downcast_ref::<Error>() {
                    error_value("error", &error.0)
                } else {
                    std::panic::resume_unwind(payload);
                };
                let caller_frames = std::mem::take(&mut self.frames);
                let saved_regs = self.regs.clone();
                let saved_stack = self.stack.clone();
                let handler_result = catch_unwind(AssertUnwindSafe(|| {
                    self.run_with_args(handler, &[error])
                }));
                self.frames.clear();
                self.frames = caller_frames;
                self.regs = saved_regs;
                self.stack = saved_stack;
                match handler_result {
                    Ok(value) => value,
                    Err(payload) => std::panic::resume_unwind(payload),
                }
            }
        }
    }

    fn run_unwind_protect(&mut self, body: Value, cleanup: Value) -> Value {
        let body = Self::expect_closure(body, "unwind_protect body");
        let cleanup = Self::expect_closure(cleanup, "unwind_protect cleanup");

        let caller_frames = std::mem::take(&mut self.frames);
        let saved_regs = self.regs.clone();
        let saved_stack = self.stack.clone();
        let body_result = catch_unwind(AssertUnwindSafe(|| self.run(body)));
        self.frames.clear();
        self.frames = caller_frames;
        self.regs = saved_regs;
        self.stack = saved_stack;

        let pending_raise = match &body_result {
            Err(payload) if payload.is::<MitaRaise>() => take_raise_value(),
            _ => None,
        };

        let caller_frames = std::mem::take(&mut self.frames);
        let cleanup_regs = self.regs.clone();
        let cleanup_stack = self.stack.clone();
        let cleanup_result = catch_unwind(AssertUnwindSafe(|| self.run(cleanup)));
        self.frames.clear();
        self.frames = caller_frames;
        self.regs = cleanup_regs;
        self.stack = cleanup_stack;

        if let Err(payload) = cleanup_result {
            std::panic::resume_unwind(payload);
        }

        if let Some(value) = pending_raise {
            set_raise_value(value);
        }

        match body_result {
            Ok(value) => value,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }

    pub fn reset_after_error(&mut self) {
        self.frames.clear();
        self.stack.clear();
        self.regs = std::array::from_fn(|_| Value::Nil);
        clear_raise_value();
    }

    fn frame(&self) -> &CallFrame {
        self.frames.last().unwrap()
    }

    fn reg(&self, idx: u8) -> &Value {
        &self.regs[idx as usize]
    }

    fn set_reg(&mut self, idx: u8, val: Value) {
        if idx != X0 {
            self.regs[idx as usize] = val;
        }
    }

    fn invoke_builtin(&mut self, idx: usize, args: &[Value]) -> Value {
        if self.sandboxed {
            let name = self.builtin_names.get(idx).map(String::as_str).unwrap_or("");
            if is_sandboxed_builtin(name) {
                runtime_error(
                    "sandbox",
                    format!("{} is disabled in sandbox mode", name),
                );
            }
        }
        (self.builtins[idx])(self, args)
    }

    fn fill_missing_optionals(&mut self, closure: &Closure, argc: usize) {
        let max_fixed = closure.func.num_fixed as usize;
        for i in argc..max_fixed {
            self.regs[X10 as usize + i] = Value::Nil;
        }
    }

    fn trace_enter(&self, closure: &Closure, argc: usize) {
        if self.trace_calls {
            eprintln!(
                "{}-> {} ({})",
                "  ".repeat(self.frames.len()),
                closure.func.name,
                argc
            );
        }
    }

    fn trace_ret_current(&self, value: &Value) {
        if self.trace_calls && self.frames.len() > 1 {
            let name = self.frame().closure.func.name.clone();
            self.trace_ret(&name, value);
        }
    }

    fn trace_ret(&self, name: &str, value: &Value) {
        if self.trace_calls {
            eprintln!(
                "{}<- {} => {}",
                "  ".repeat(self.frames.len().saturating_sub(1)),
                name,
                value
            );
        }
    }

    fn enter_closure(&mut self, closure: Rc<Closure>, return_pc: usize, result_reg: u8, argc: usize) {
        check_arity(&closure, argc);
        self.profile_enter(&closure.func.name);
        self.trace_enter(&closure, argc);
        self.fill_missing_optionals(&closure, argc);
        if closure.func.variadic {
            let fixed = closure.func.num_fixed as usize;
            let mut list = Value::Nil;
            for i in (fixed..argc).rev() {
                list = Value::Cons(Rc::new((self.regs[X10 as usize + i].clone(), list)));
            }
            self.regs[X10 as usize + fixed] = list;
        }

        // Preserve the caller's register file. The compiler allocates
        // registers linearly up to X63, and a callee may use any of them, so
        // all caller-saved registers must be restored on return.
        let mut saved = Vec::with_capacity(56);
        for i in 8..64 {
            saved.push(self.regs[i].clone());
        }

        self.frames.push(CallFrame {
            closure: closure.clone(),
            return_pc,
            saved_regs: saved,
            result_reg,
            pc: 0,
            cells: new_cells(closure.func.num_locals),
        });
    }

    }

fn new_cells(count: u16) -> Vec<Rc<RefCell<Value>>> {
    (0..count)
        .map(|_| {
            let cell = Rc::new(RefCell::new(Value::Nil));
            crate::vm::gc::register_cell(&cell);
            cell
        })
        .collect()
}

fn error_value(kind: &str, message: &str) -> Value {
    let payload = Value::Cons(Rc::new((
        Value::String(message.into()),
        Value::Nil,
    )));
    let fields = Value::Cons(Rc::new((
        Value::Symbol(kind.into()),
        payload,
    )));
    Value::Cons(Rc::new((Value::Symbol("error".into()), fields)))
}

fn check_arity(closure: &Closure, argc: usize) {
    let expected = closure.func.num_params as usize;
    let max_fixed = closure.func.num_fixed as usize;
    let valid = if closure.func.variadic {
        argc >= expected
    } else {
        argc >= expected && argc <= max_fixed
    };
    if !valid {
        let expectation = if closure.func.variadic {
            format!("at least {}", expected)
        } else if max_fixed > expected {
            format!("{} to {}", expected, max_fixed)
        } else {
            format!("{}", expected)
        };
        runtime_error(
            "arity",
            format!(
                "arity mismatch: {} expected {} args, got {}",
                closure.func.name, expectation, argc
            ),
        );
    }
}

fn values_equal(a: &Value, b: &Value) -> bool {
    use Value::*;
    match (a, b) {
        (Nil, Nil) => true,
        (Number(a), Number(b)) => a == b,
        (Float(a), Float(b)) => a == b,
        (Rational(a, b), Rational(c, d)) => a == c && b == d,
        (Rational(a, b), Number(c)) | (Number(c), Rational(a, b)) => {
            *a as i128 == *c as i128 * *b as i128
        }
        (Rational(a, b), Float(c)) | (Float(c), Rational(a, b)) => {
            *a as f64 / *b as f64 == *c
        }
        (Char(a), Char(b)) => a == b,
        (Number(a), Float(b)) | (Float(b), Number(a)) => *a as f64 == *b,
        (Bool(a), Bool(b)) => a == b,
        (String(a), String(b)) => a == b,
        (Symbol(a), Symbol(b)) => a == b,
        (Cons(a), Cons(b)) => values_equal(&a.0, &b.0) && values_equal(&a.1, &b.1),
        (Values(a), Values(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| values_equal(x, y))
        }
        (Vector(a), Vector(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            let a = a.borrow();
            let b = b.borrow();
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| values_equal(x, y))
        }
        (HashTable(a), HashTable(b)) => Rc::ptr_eq(a, b),
        (Bytes(a), Bytes(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            *a.borrow() == *b.borrow()
        }
        (Struct(a), Struct(b)) => Rc::ptr_eq(a, b),
        (Port(a), Port(b)) => Rc::ptr_eq(a, b),
        (InputPort(a), InputPort(b)) => Rc::ptr_eq(a, b),
        (FileOutputPort(a), FileOutputPort(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

fn is_sandboxed_builtin(name: &str) -> bool {
    matches!(
        name,
        "mite"
            | "mite_str"
            | "sys_system"
            | "sys_read_file"
            | "sys_write_file"
            | "sys_append_file"
            | "sys_delete_file"
            | "sys_rename_file"
            | "sys_mkdir"
            | "sys_is_dir"
            | "sys_file_size"
            | "sys_list_dir"
            | "sys_file_exists"
            | "sys_setenv"
            | "sys_unsetenv"
            | "sys_listen"
            | "sys_accept"
            | "sys_connect"
            | "sys_tls_listen"
            | "sys_set_nonblocking"
            | "sys_wait_readable"
            | "sys_read_http_timeout"
            | "sys_spawn"
            | "sys_waitpid"
            | "sys_kill"
    )
}
