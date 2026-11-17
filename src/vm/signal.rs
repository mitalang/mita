use std::collections::HashMap;
use std::rc::Rc;

use libc::{c_int, sigaction, sigset_t, SIG_BLOCK, SIG_DFL, SIG_IGN, SIG_SETMASK};

use crate::vm::builtins;
use crate::vm::exec::VM;
use crate::vm::value::{Closure, Value};

pub struct HandlerVm {
    vm: VM,
    closure: Rc<Closure>,
    arity: usize,
}

static mut HANDLERS: Vec<Option<HandlerVm>> = Vec::new();

fn handlers() -> &'static mut Vec<Option<HandlerVm>> {
    unsafe {
        let ptr = std::ptr::addr_of_mut!(HANDLERS);
        if (*ptr).is_empty() {
            (*ptr).resize_with(64, || None);
        }
        &mut *ptr
    }
}

extern "C" fn trampoline(sig: c_int) {
    let handler = {
        let handlers = handlers();
        match handlers.get_mut(sig as usize).and_then(|slot| slot.as_mut()) {
            Some(handler) => handler,
            None => return,
        }
    };

    let closure = handler.closure.clone();
    let arg = Value::Number(sig as i64);
    let args: &[Value] = if handler.arity > 0 {
        std::slice::from_ref(&arg)
    } else {
        &[]
    };
    let _ = handler.vm.run_with_args(closure, args);
}

pub enum Disposition {
    Default,
    Ignore,
    Handler { closure: Rc<Closure>, arity: usize },
}

fn block_signal(sig: c_int) -> Result<sigset_t, String> {
    let mut set: sigset_t = unsafe { std::mem::zeroed() };
    let mut old: sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, sig);
        if libc::sigprocmask(SIG_BLOCK, &set, &mut old) != 0 {
            return Err(format!(
                "sigprocmask failed: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(old)
}

fn restore_mask(old: &sigset_t) {
    unsafe {
        libc::sigprocmask(SIG_SETMASK, old, std::ptr::null_mut());
    }
}

pub fn install(
    sig: c_int,
    disposition: Disposition,
    flags: c_int,
    globals: HashMap<String, Value>,
) -> Result<(), String> {
    if !(1..64).contains(&sig) {
        return Err(format!("invalid signal number: {}", sig));
    }

    let old_mask = block_signal(sig)?;

    let handler_vm = match &disposition {
        Disposition::Handler { closure, arity } => {
            if *arity > 1 {
                restore_mask(&old_mask);
                return Err("signal handler must take 0 or 1 arguments".to_string());
            }
            let mut vm = VM::new();
            builtins::register_all(&mut vm);
            for (name, value) in globals {
                vm.define_global(&name, value);
            }
            Some(HandlerVm {
                vm,
                closure: closure.clone(),
                arity: *arity,
            })
        }
        _ => None,
    };

    let handlers = handlers();
    handlers[sig as usize] = handler_vm;

    let mut action: sigaction = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut action.sa_mask);
    }
    action.sa_flags = flags;
    action.sa_sigaction = match &disposition {
        Disposition::Default => SIG_DFL,
        Disposition::Ignore => SIG_IGN,
        Disposition::Handler { .. } => trampoline as *const () as libc::sighandler_t,
    };

    let result = unsafe { libc::sigaction(sig, &action, std::ptr::null_mut()) };
    restore_mask(&old_mask);

    if result != 0 {
        handlers[sig as usize] = None;
        return Err(format!(
            "sigaction({}) failed: {}",
            sig,
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}
