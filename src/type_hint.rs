//! Erased, Hilichurlian type hints.
//!
//! MITA is dynamically typed. `sama` (shaman / classification) is a compiler
//! directive, not a runtime check: it carries a type tag for the compiler but
//! evaluates to the wrapped expression (or `nya`) and never inspects the value.
//!
//! Type tags are Hilichurlian machine-dialect words:
//!
//! | tag | type |
//! |-----|------|
//! | `mani` | number (hand / count / five) |
//! | `sadaberu` | string (`sada` solidify + `beru` speech) |
//! | `da` | bool |
//! | `unusi` | symbol / atom |
//! | `upa` | cons |
//! | `nya` | nil |
//! | `muhe` | closure |
//! | `beru` | builtin |
//! | `todo` | any |

use std::rc::Rc;

use crate::expr::Expr;

pub const TYPE_TAGS: &[&str] = &[
    "mani", "sadaberu", "da", "unusi", "upa", "nya", "muhe", "beru", "todo",
];

pub enum SamaForm {
    Hint(Rc<Expr>),
    Declare,
}

pub fn is_type_tag(name: &str) -> bool {
    TYPE_TAGS.contains(&name)
}

/// Collect a proper argument list. Returns `None` for a dotted list.
pub fn proper_list(expr: &Expr) -> Option<Vec<Rc<Expr>>> {
    let mut args = Vec::new();
    let mut current = expr;
    loop {
        match current {
            Expr::Nil => return Some(args),
            Expr::Cons { lawa, kucha } => {
                args.push(lawa.clone());
                current = kucha.as_ref();
            }
            Expr::Atom(_) => return None,
        }
    }
}

/// Parse the two shapes of `sama`:
///
/// ```lisp
/// (sama mani (celi 1 2))                ; hint: evaluate the expression
/// (sama ((mani n) (sadaberu s)))        ; declaration: returns nya
/// ```
pub fn parse_sama(args: &[Rc<Expr>]) -> Result<SamaForm, String> {
    if args.len() == 2 {
        let tag = args[0]
            .get_atom()
            .ok_or_else(|| "sama: type tag must be a symbol".to_string())?;
        if !is_type_tag(&tag.text) {
            return Err(format!("unknown type tag: {}", tag.text));
        }
        return Ok(SamaForm::Hint(args[1].clone()));
    }

    if args.len() == 1 {
        let declarations = proper_list(&args[0])
            .ok_or_else(|| "sama: declarations must be a proper list".to_string())?;
        for declaration in declarations {
            let items = proper_list(&declaration)
                .ok_or_else(|| "sama: each declaration must be (<type> <var> ...)".to_string())?;
            if items.is_empty() {
                continue;
            }
            let tag = items[0]
                .get_atom()
                .ok_or_else(|| "sama: type tag must be a symbol".to_string())?;
            if !is_type_tag(&tag.text) {
                return Err(format!("unknown type tag: {}", tag.text));
            }
            if items.len() < 2 {
                return Err("sama: (<type> <var> ...) needs at least one variable".to_string());
            }
            for var in &items[1..] {
                if var.get_atom().is_none() {
                    return Err("sama: variable names must be symbols".to_string());
                }
            }
        }
        return Ok(SamaForm::Declare);
    }

    Err("sama expects (<type> <expr>) or (((<type> <var> ...) ...))".to_string())
}
