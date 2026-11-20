use std::cell::RefCell;
use std::fmt;

use crate::vm::value::Value;

thread_local! {
    static RAISE_VALUE: RefCell<Option<Value>> = RefCell::new(None);
}

/// Panic payload used by `raise` so the VM can distinguish explicit MITA
/// errors from ordinary Rust panics.
pub struct MitaRaise;

#[derive(Debug, Clone)]
pub struct RuntimeError {
    pub kind: &'static str,
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

pub fn runtime_error(kind: &'static str, message: impl Into<String>) -> ! {
    std::panic::panic_any(RuntimeError {
        kind,
        message: message.into(),
    })
}

pub fn raise_value(value: Value) -> ! {
    RAISE_VALUE.with(|slot| *slot.borrow_mut() = Some(value));
    std::panic::panic_any(MitaRaise)
}

pub fn take_raise_value() -> Option<Value> {
    RAISE_VALUE.with(|slot| slot.borrow_mut().take())
}

pub fn set_raise_value(value: Value) {
    RAISE_VALUE.with(|slot| *slot.borrow_mut() = Some(value));
}

pub fn clear_raise_value() {
    RAISE_VALUE.with(|slot| *slot.borrow_mut() = None);
}
