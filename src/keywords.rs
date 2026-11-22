//! Canonical Hilichurlian keyword names.
//!
//! The language surface uses Hilichurlian keywords. Older English spellings
//! remain as compatibility aliases; `canonical` maps them to the Hilichurlian
//! form before the compiler/evaluator dispatches.

pub fn canonical(name: &str) -> &str {
    match name {
        "quasiquote" => "platashato",
        "unquote" => "nyeplata",
        "unquote-splicing" => "nyeplatatomo",
        "letrec" => "zidokuzi",
        "while" => "domusi",
        "case" => "dalasi",
        "guard" => "platasi",
        "unwind-protect" | "unwind_protect" => "plataunta",
        "raise" => "upano",
        "module" => "tigasada",
        "import" => "movoin",
        "export" => "valomovo",
        "defmacro" => "samasada",
        other => other,
    }
}

pub fn is_legacy_alias(name: &str) -> bool {
    canonical(name) != name
}
