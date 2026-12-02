#![feature(deref_patterns)]
pub mod text;
pub mod ast;
pub mod parser;

pub use ast::*;
pub use parser::parser;