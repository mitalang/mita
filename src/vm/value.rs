use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::cell::RefCell;

use crate::vm::bigint::BigInt;

#[derive(Clone)]
pub enum Value {
    Nil,
    Number(i64),
    Rational(i64, i64),
    Float(f64),
    Complex(f64, f64),
    BigInt(Rc<BigInt>),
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
    Values(Rc<Vec<Value>>),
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
    pub files: Vec<Rc<str>>,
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
    Rational(i64, i64),
    Float(u64),
    Complex(u64, u64),
    BigInt(String),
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
            Value::Rational(n, d) => Some(HashKey::Rational(*n, *d)),
            Value::Float(n) => Some(HashKey::Float(n.to_bits())),
            Value::Complex(re, im) => Some(HashKey::Complex(re.to_bits(), im.to_bits())),
            Value::BigInt(value) => Some(HashKey::BigInt(value.to_string())),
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
            HashKey::Rational(n, d) => Value::Rational(*n, *d),
            HashKey::Float(bits) => Value::Float(f64::from_bits(*bits)),
            HashKey::Complex(re, im) => {
                Value::Complex(f64::from_bits(*re), f64::from_bits(*im))
            }
            HashKey::BigInt(text) => Value::BigInt(Rc::new(
                BigInt::parse(text).expect("normalized bigint key"),
            )),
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
            Value::Bool(false) | Value::Nil | Value::Values(_) => false,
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
            Value::Rational(n, d) => {
                if *d == 1 {
                    *n
                } else {
                    crate::vm::error::runtime_error(
                        "type",
                        format!("expect integer, got rational {:?}", self),
                    )
                }
            }
            Value::BigInt(value) => value.to_i64().unwrap_or_else(|| {
                crate::vm::error::runtime_error("type", "expect integer, got bignum")
            }),
            Value::Nil => 0,
            _ => crate::vm::error::runtime_error(
                "type",
                format!("expect number, got {:?}", self),
            ),
        }
    }

    pub fn is_numeric(&self) -> bool {
        matches!(
            self,
            Value::Number(_)
                | Value::Rational(_, _)
                | Value::Float(_)
                | Value::Complex(_, _)
                | Value::BigInt(_)
        )
    }

    pub fn as_f64(&self) -> f64 {
        match self {
            Value::Number(n) => *n as f64,
            Value::Rational(n, d) => *n as f64 / *d as f64,
            Value::Float(n) => *n,
            Value::Complex(_, _) => crate::vm::error::runtime_error(
                "type",
                "expect real number, got complex",
            ),
            Value::BigInt(value) => value.to_f64(),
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
            Value::Rational(_, _) => "rational",
            Value::Float(_) => "float",
            Value::Complex(_, _) => "complex",
            Value::BigInt(_) => "bignum",
            Value::Char(_) => "char",
            Value::Bool(_) => "bool",
            Value::String(_) => "string",
            Value::Symbol(_) => "symbol",
            Value::Cons(_) => "cons",
            Value::Vector(_) => "vector",
            Value::HashTable(_) => "mitotiga",
            Value::Bytes(_) => "bytes",
            Value::Struct(_) => "struct",
            Value::Port(_) | Value::InputPort(_) | Value::FileOutputPort(_) => "port",
            Value::Closure(_) => "closure",
            Value::Builtin(_) => "builtin",
            Value::Values(_) => "values",
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nil => write!(f, "nil"),
            Value::Number(n) => write!(f, "{}", n),
            Value::Rational(n, d) => {
                if *d == 1 {
                    write!(f, "{}", n)
                } else {
                    write!(f, "{}/{}", n, d)
                }
            }
            Value::Float(n) => write!(f, "{:?}", n),
            Value::BigInt(value) => write!(f, "{}", value),
            Value::Complex(re, im) => {
                if *re == 0.0 {
                    if *im == 1.0 {
                        write!(f, "i")
                    } else if *im == -1.0 {
                        write!(f, "-i")
                    } else {
                        write!(f, "{}i", im)
                    }
                } else if *im == 0.0 {
                    write!(f, "{}", re)
                } else if *im > 0.0 {
                    write!(f, "{}+{}i", re, im)
                } else {
                    write!(f, "{}{}i", re, im)
                }
            }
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
                write!(f, "#<mitotiga {}>", table.borrow().len())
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
            Value::Values(items) => {
                write!(f, "#<values")?;
                for item in items.iter() {
                    write!(f, " {:?}", item)?;
                }
                write!(f, ">")
            }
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
    Rationals(i64, i64, i64, i64),
    Floats(f64, f64),
    Complexs(f64, f64, f64, f64),
    BigInts(Rc<BigInt>, Rc<BigInt>),
}

pub fn as_complex(value: &Value) -> (f64, f64) {
    match value {
        Value::Complex(re, im) => (*re, *im),
        other => (other.as_f64(), 0.0),
    }
}

pub fn numeric_pair(a: &Value, b: &Value) -> NumericPair {
    if matches!(a, Value::Complex(_, _)) || matches!(b, Value::Complex(_, _)) {
        let (ar, ai) = as_complex(a);
        let (br, bi) = as_complex(b);
        return NumericPair::Complexs(ar, ai, br, bi);
    }
    if matches!(a, Value::BigInt(_)) || matches!(b, Value::BigInt(_)) {
        if matches!(a, Value::Rational(_, _) | Value::Float(_))
            || matches!(b, Value::Rational(_, _) | Value::Float(_))
        {
            return NumericPair::Floats(a.as_f64(), b.as_f64());
        }
        let a = match a {
            Value::BigInt(value) => value.clone(),
            other => Rc::new(BigInt::from_i64(other.as_number())),
        };
        let b = match b {
            Value::BigInt(value) => value.clone(),
            other => Rc::new(BigInt::from_i64(other.as_number())),
        };
        return NumericPair::BigInts(a, b);
    }
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
        return NumericPair::Floats(a.as_f64(), b.as_f64());
    }
    match (a, b) {
        (Value::Rational(an, ad), Value::Rational(bn, bd)) => {
            NumericPair::Rationals(*an, *ad, *bn, *bd)
        }
        (Value::Rational(an, ad), _) => {
            let b = b.as_number();
            NumericPair::Rationals(*an, *ad, b, 1)
        }
        (_, Value::Rational(bn, bd)) => {
            let a = a.as_number();
            NumericPair::Rationals(a, 1, *bn, *bd)
        }
        _ => NumericPair::Ints(a.as_number(), b.as_number()),
    }
}

fn gcd(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Normalizes a rational, reducing by gcd and keeping the denominator positive.
pub fn make_rational(num: i64, den: i64) -> Value {
    if den == 0 {
        crate::vm::error::runtime_error("division-by-zero", "ratio: zero denominator");
    }
    if num == 0 {
        return Value::Rational(0, 1);
    }
    let g = gcd(num, den);
    let mut n = num / g;
    let mut d = den / g;
    if d < 0 {
        n = -n;
        d = -d;
    }
    Value::Rational(n, d)
}

pub fn rational_add(an: i64, ad: i64, bn: i64, bd: i64) -> Value {
    let num = an as i128 * bd as i128 + bn as i128 * ad as i128;
    let den = ad as i128 * bd as i128;
    rational_from_i128(num, den)
}

pub fn rational_sub(an: i64, ad: i64, bn: i64, bd: i64) -> Value {
    let num = an as i128 * bd as i128 - bn as i128 * ad as i128;
    let den = ad as i128 * bd as i128;
    rational_from_i128(num, den)
}

pub fn rational_mul(an: i64, ad: i64, bn: i64, bd: i64) -> Value {
    rational_from_i128(an as i128 * bn as i128, ad as i128 * bd as i128)
}

pub fn rational_div(an: i64, ad: i64, bn: i64, bd: i64) -> Value {
    if bn == 0 {
        crate::vm::error::runtime_error("division-by-zero", "div 0");
    }
    rational_from_i128(an as i128 * bd as i128, ad as i128 * bn as i128)
}

fn rational_from_i128(num: i128, den: i128) -> Value {
    if num < i64::MIN as i128
        || num > i64::MAX as i128
        || den < i64::MIN as i128
        || den > i64::MAX as i128
    {
        overflow("rational");
    }
    make_rational(num as i64, den as i64)
}

pub fn rational_cmp(an: i64, ad: i64, bn: i64, bd: i64) -> std::cmp::Ordering {
    let left = an as i128 * bd as i128;
    let right = bn as i128 * ad as i128;
    left.cmp(&right)
}

pub fn numeric_add(a: &Value, b: &Value) -> Value {
    match numeric_pair(a, b) {
        NumericPair::Ints(a, b) => Value::Number(int_add(a, b)),
        NumericPair::Rationals(an, ad, bn, bd) => rational_add(an, ad, bn, bd),
        NumericPair::Floats(a, b) => Value::Float(a + b),
        NumericPair::Complexs(ar, ai, br, bi) => Value::Complex(ar + br, ai + bi),
        NumericPair::BigInts(a, b) => Value::BigInt(Rc::new(a.add(&b))),
    }
}

pub fn numeric_sub(a: &Value, b: &Value) -> Value {
    match numeric_pair(a, b) {
        NumericPair::Ints(a, b) => Value::Number(int_sub(a, b)),
        NumericPair::Rationals(an, ad, bn, bd) => rational_sub(an, ad, bn, bd),
        NumericPair::Floats(a, b) => Value::Float(a - b),
        NumericPair::Complexs(ar, ai, br, bi) => Value::Complex(ar - br, ai - bi),
        NumericPair::BigInts(a, b) => Value::BigInt(Rc::new(a.sub(&b))),
    }
}

pub fn numeric_mul(a: &Value, b: &Value) -> Value {
    match numeric_pair(a, b) {
        NumericPair::Ints(a, b) => Value::Number(int_mul(a, b)),
        NumericPair::Rationals(an, ad, bn, bd) => rational_mul(an, ad, bn, bd),
        NumericPair::Floats(a, b) => Value::Float(a * b),
        NumericPair::Complexs(ar, ai, br, bi) => {
            Value::Complex(ar * br - ai * bi, ar * bi + ai * br)
        }
        NumericPair::BigInts(a, b) => Value::BigInt(Rc::new(a.mul(&b))),
    }
}

pub fn numeric_div(a: &Value, b: &Value) -> Value {
    match numeric_pair(a, b) {
        NumericPair::Ints(a, b) => {
            if b == 0 {
                crate::vm::error::runtime_error("division-by-zero", "div 0");
            }
            Value::Number(int_div(a, b))
        }
        NumericPair::Rationals(an, ad, bn, bd) => rational_div(an, ad, bn, bd),
        NumericPair::Floats(a, b) => {
            if b == 0.0 {
                crate::vm::error::runtime_error("division-by-zero", "div 0");
            }
            Value::Float(a / b)
        }
        NumericPair::Complexs(ar, ai, br, bi) => {
            let denom = br * br + bi * bi;
            if denom == 0.0 {
                crate::vm::error::runtime_error("division-by-zero", "div 0");
            }
            Value::Complex((ar * br + ai * bi) / denom, (ai * br - ar * bi) / denom)
        }
        NumericPair::BigInts(a, b) => {
            match a.div_rem(&b) {
                Ok((quotient, _)) => Value::BigInt(Rc::new(quotient)),
                Err(_) => crate::vm::error::runtime_error("division-by-zero", "div 0"),
            }
        }
    }
}

pub fn numeric_rem(a: &Value, b: &Value) -> Value {
    match numeric_pair(a, b) {
        NumericPair::Ints(a, b) => {
            if b == 0 {
                crate::vm::error::runtime_error("division-by-zero", "mod 0");
            }
            Value::Number(int_rem(a, b))
        }
        NumericPair::BigInts(a, b) => match a.div_rem(&b) {
            Ok((_, remainder)) => Value::BigInt(Rc::new(remainder)),
            Err(_) => crate::vm::error::runtime_error("division-by-zero", "mod 0"),
        },
        _ => crate::vm::error::runtime_error(
            "type",
            "mod: rational and float remainders are not supported",
        ),
    }
}

pub fn numeric_cmp(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match numeric_pair(a, b) {
        NumericPair::Ints(a, b) => Some(a.cmp(&b)),
        NumericPair::Rationals(an, ad, bn, bd) => Some(rational_cmp(an, ad, bn, bd)),
        NumericPair::Floats(a, b) => a.partial_cmp(&b),
        NumericPair::Complexs(_, _, _, _) => None,
        NumericPair::BigInts(a, b) => Some(a.cmp_value(&b)),
    }
}

pub fn numeric_equal(a: &Value, b: &Value) -> bool {
    match numeric_pair(a, b) {
        NumericPair::Ints(a, b) => a == b,
        NumericPair::Rationals(an, ad, bn, bd) => an == bn && ad == bd,
        NumericPair::Floats(a, b) => a == b,
        NumericPair::Complexs(ar, ai, br, bi) => ar == br && ai == bi,
        NumericPair::BigInts(a, b) => a == b,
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
