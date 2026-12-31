//! `cgso`: outlines (`outline.plan`) on `cgs`.

#![forbid(unsafe_code)]

pub mod brief;
pub mod checks;
pub mod generator;
pub mod outline;
pub mod prompt;
pub mod style;
pub mod usual;

pub use generator::Outlines;
