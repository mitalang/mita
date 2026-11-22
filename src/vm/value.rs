use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::cell::RefCell;

#[derive(Clone)]
pub enum Value {
    Nil,
    Number(i64),
    Float(f64),
    Char(char),
    Bool(bool),
    String(Rc<str>),
    Symbol(Rc<str>),
    Cons(Rc<(Value, Value)>),
    Vector(Rc<RefCell<Vec<Value>>>),
    HashTable(Rc<RefCell<HashMap<HashKey, Value>>>),
    Bytes(Rc<RefCell<Vec<u8>>>),
    Struct(Rc<RefCell<StructValue>>),
    Port(Rc<RefCell<OutputPort>>),
    InputPort(Rc<RefCell<InputPort>>),
    FileOutputPort(Rc<RefCell<FileOutputPort>>),
    Closure(Rc<Closure>),
    Builtin(u16),
}

#[derive(Clone)]
pub struct Closure {
    pub func: Rc<FuncObject>,
    pub upvalues: Vec<Rc<RefCell<Value>>>,
}

#[derive(Clone)]
pub struct FuncObject {
    pub name: String,
    pub bytecode: Vec<u32>,
    pub const_pool: Vec<Value>,
    pub num_params: u8,
    pub num_fixed: u8,
    pub num_locals: u16,
    pub used_regs: u8,
    pub variadic: bool,
    pub upvalues: Vec<UpvalueDesc>,
    pub spans: Vec<(usize, usize)>,
    pub doc: Option<String>,
}

#[derive(Clone)]
pub struct OutputPort {
    pub buffer: String,
    pub open: bool,
}

#[derive(Clone)]
pub struct InputPort {
    pub text: String,
    pub pos: usize,
    pub open: bool,
    pub name: Option<String>,
}

pub struct FileOutputPort {
    pub file: std::fs::File,
    pub path: String,
    pub open: bool,
}

#[derive(Clone)]
pub struct StructValue {
    pub name: Rc<str>,
    pub fields: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum HashKey {
    Nil,
    Bool(bool),
    Number(i64),
    Float(u64),
    Char(char),
    String(Rc<str>),
    Symbol(Rc<str>),
}

impl HashKey {
    pub fn from_value(value: &Value) -> Option<HashKey> {
        match value {
            Value::Nil => Some(HashKey::Nil),
            Value::Bool(b) => Some(HashKey::Bool(*b)),
            Value::Number(n) => Some(HashKey::Number(*n)),
            Value::Float(n) => Some(HashKey::Float(n.to_bits())),
            Value::Char(c) => Some(HashKey::Char(*c)),
            Value::String(s) => Some(HashKey::String(s.clone())),
            Value::Symbol(s) => Some(HashKey::Symbol(s.clone())),
            _ => None,
        }
    }

    pub fn to_value(&self) -> Value {
        match self {
            HashKey::Nil => Value::Nil,
            HashKey::Bool(b) => Value::Bool(*b),
            HashKey::Number(n) => Value::Number(*n),
            HashKey::Float(bits) => Value::Float(f64::from_bits(*bits)),
            HashKey::Char(c) => Value::Char(*c),
            HashKey::String(s) => Value::String(s.clone()),
            HashKey::Symbol(s) => Value::Symbol(s.clone()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum UpvalueDesc {
    Local(u16),
    Upvalue(u16),
}

impl Value {
    pub fn new_vector(items: Vec<Value>) -> Value {
        let rc = Rc::new(RefCell::new(items));
        crate::vm::gc::register_vector(&rc);
        Value::Vector(rc)
    }

    pub fn new_hash_table(map: HashMap<HashKey, Value>) -> Value {
        let rc = Rc::new(RefCell::new(map));
        crate::vm::gc::register_hash_table(&rc);
        Value::HashTable(rc)
    }

    pub fn new_struct(name: Rc<str>, fields: Vec<Value>) -> Value {
        let rc = Rc::new(RefCell::new(StructValue { name, fields }));
        crate::vm::gc::register_struct(&rc);
        Value::Struct(rc)
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Bool(false) | Value::Nil => false,
            _ => true,
        }
    }

    pub fn is_nil(&self) -> bool {
        matches!(self, Value::Nil)
    }

    /// Human-readable form used by `display`: strings and chars are raw,
    /// while everything else uses the machine-readable printer.
    pub fn display_string(&self) -> String {
        match self {
            Value::String(s) | Value::Symbol(s) => s.to_string(),
            Value::Char(c) => c.to_string(),
            other => other.to_string(),
        }
    }

    pub fn as_number(&self) -> i64 {
        match self {
            Value::Number(n) => *n,
            Value::Nil => 0,
            _ => crate::vm::error::runtime_error(
                "type",
                format!("expect number, got {:?}", self),
            ),
        }
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, Value::Number(_) | Value::Float(_))
    }

    pub fn as_f64(&self) -> f64 {
        match self {
            Value::Number(n) => *n as f64,
            Value::Float(n) => *n,
            Value::Nil => 0.0,
            _ => crate::vm::error::runtime_error(
                "type",
                format!("expect number, got {:?}", self),
            ),
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Number(_) => "number",
            Value::Float(_) => "float",
            Value::Char(_) => "char",
            Value::Bool(_) => "bool",
            Value::String(_) => "string",
            Value::Symbol(_) => "symbol",
            Value::Cons(_) => "cons",
            Value::Vector(_) => "vector",
            Value::HashTable(_) => "hash-table",
            Value::Bytes(_) => "bytes",
            Value::Struct(_) => "struct",
            Value::Port(_) | Value::InputPort(_) | Value::FileOutputPort(_) => "port",
            Value::Closure(_) => "closure",
            Value::Builtin(_) => "builtin",
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nil => write!(f, "nil"),
            Value::Number(n) => write!(f, "{}", n),
            Value::Float(n) => write!(f, "{:?}", n),
            Value::Char(c) => write!(f, "{}", crate::token::char_display(*c)),
            Value::Bool(b) => write!(f, "{}", if *b { "da" } else { "nye" }),
            Value::String(s) => write!(f, "\"{}\"", escape_string(s)),
            Value::Symbol(s) => write!(f, "{}", s),
            Value::Cons(pair) => {
                write!(f, "(")?;
                fmt_cons(&pair.0, &pair.1, f)?;
                write!(f, ")")
            }
            Value::Vector(items) => {
                write!(f, "#(")?;
                for (i, item) in items.borrow().iter().enumerate() {
                    if i > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{:?}", item)?;
                }
                write!(f, ")")
            }
            Value::HashTable(table) => {
                write!(f, "#<hash-table {}>", table.borrow().len())
            }
            Value::Bytes(items) => {
                write!(f, "#u8(")?;
                for (i, byte) in items.borrow().iter().enumerate() {
                    if i > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{}", byte)?;
                }
                write!(f, ")")
            }
            Value::Struct(record) => {
                let record = record.borrow();
                write!(f, "#<{}", record.name)?;
                for field in &record.fields {
                    write!(f, " {:?}", field)?;
                }
                write!(f, ">")
            }
            Value::Port(port) => {
                if port.borrow().open {
                    write!(f, "#<output-string>")
                } else {
                    write!(f, "#<output-string closed>")
                }
            }
            Value::InputPort(port) => {
                let port = port.borrow();
                let kind = if let Some(name) = &port.name {
                    format!("#<input-file \"{}\">", name)
                } else {
                    "#<input-string>".to_string()
                };
                if port.open {
                    write!(f, "{}", kind)
                } else {
                    write!(f, "{} (closed)", kind)
                }
            }
            Value::FileOutputPort(port) => {
                let port = port.borrow();
                if port.open {
                    write!(f, "#<output-file \"{}\">", port.path)
                } else {
                    write!(f, "#<output-file \"{}\" closed>", port.path)
                }
            }
            Value::Closure(c) => write!(f, "<closure {}:u003e", c.func.name),
            Value::Builtin(idx) => write!(f, "<builtin {}:u003e", idx),
        }
    }
}

fn fmt_cons(car: &Value, cdr: &Value, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{:?}", car)?;
    match cdr {
        Value::Nil => {},
        Value::Cons(pair) => {
            write!(f, " ")?;
            fmt_cons(&pair.0, &pair.1, f)?;
        }
        other => write!(f, " . {:?}", other)?,
    }
    Ok(())
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

/// Numeric operands after int/float promotion. Any float operand promotes the
/// integer side, so `1 + 1.5` is `2.5` rather than a type error.
pub enum NumericPair {
    Ints(i64, i64),
    Floats(f64, f64),
}

pub fn numeric_pair(a: &Value, b: &Value) -> NumericPair {
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
        NumericPair::Floats(a.as_f64(), b.as_f64())
    } else {
        NumericPair::Ints(a.as_number(), b.as_number())
    }
}

fn escape_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            other => out.push(other),
        }
    }
    out
}

fn overflow(op: &str) -> ! {
    crate::vm::error::runtime_error("overflow", format!("integer overflow in {}", op))
}

pub fn int_add(a: i64, b: i64) -> i64 {
    a.checked_add(b).unwrap_or_else(|| overflow("celi"))
}

pub fn int_sub(a: i64, b: i64) -> i64 {
    a.checked_sub(b).unwrap_or_else(|| overflow("lata"))
}

pub fn int_mul(a: i64, b: i64) -> i64 {
    a.checked_mul(b).unwrap_or_else(|| overflow("kuzi"))
}

pub fn int_div(a: i64, b: i64) -> i64 {
    a.checked_div(b).unwrap_or_else(|| overflow("gusha"))
}

pub fn int_rem(a: i64, b: i64) -> i64 {
    a.checked_rem(b).unwrap_or_else(|| overflow("mod"))
}

pub fn int_abs(a: i64) -> i64 {
    a.checked_abs().unwrap_or_else(|| overflow("abs"))
}
