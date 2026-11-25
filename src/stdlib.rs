//! Embedded standard library sources.
//!
//! The standard library is embedded and loaded by the CLI by default. Build
//! with `--features nyaodumo` to omit it from the binary.

#[cfg(not(feature = "nyaodumo"))]
pub const SOURCES: &[(&str, &str)] = &[
    ("odomu/core.mita", include_str!("../odomu/core.mita")),
    ("odomu/macros.mita", include_str!("../odomu/macros.mita")),
    ("odomu/lib.mita", include_str!("../odomu/lib.mita")),
    ("odomu/seq.mita", include_str!("../odomu/seq.mita")),
];

#[cfg(feature = "nyaodumo")]
pub const SOURCES: &[(&str, &str)] = &[];
