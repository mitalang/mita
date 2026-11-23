pub mod value;
pub mod gc;
pub mod isa;
pub mod exec;
pub mod builtins;
#[cfg(unix)]
pub mod signal;

#[cfg(not(unix))]
pub mod signal {
    use std::collections::HashMap;
    use std::rc::Rc;

    use crate::vm::value::{Closure, Value};

    #[allow(dead_code)]
    pub enum Disposition {
        Default,
        Ignore,
        Handler { closure: Rc<Closure>, arity: usize },
    }

    pub fn install(
        _sig: i32,
        _disposition: Disposition,
        _flags: i32,
        _globals: HashMap<String, Value>,
    ) -> Result<(), String> {
        Err("sigaction is not supported on this platform".to_string())
    }
}
pub mod bigint;
pub mod tls;
pub mod error;

pub use value::{Value, Closure, FuncObject, UpvalueDesc};
pub use exec::{DebugHook, DebugInfo, VM};
pub use error::{MitaRaise, RuntimeError};
