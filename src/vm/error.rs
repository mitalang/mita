use std::cell::RefCell;

use crate::vm::value::Value;

thread_local! {
    static RAISE_VALUE: RefCell<Option<Value>> = RefCell::new(None);
}

/// Panic payload used by `raise` so the VM can distinguish explicit MITA
/// errors from ordinary Rust panics.
pub struct MitaRaise;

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
