use std::ops::{Deref, DerefMut};
pub use chumsky::span::SimpleSpan as Span;

/// Wraps an AST node with its corresponding source code byte span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spanned<T> {
    pub node: T,
    pub span: Span,
}

// Allows transparent access to the underlying AST node fields and methods
impl<T> Deref for Spanned<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.node
    }
}

impl<T> DerefMut for Spanned<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.node
    }
}

/// Computes the 0-based byte span of `sub` within `root`.
/// Panics or returns None if `sub` does not point into `root`.
#[inline]
#[allow(unused)] pub fn span_from_str(root: &str, sub: &str) -> Option<Span> {
    let root_start = root.as_ptr() as usize;
    let root_end = root_start + root.len();

    let sub_start = sub.as_ptr() as usize;
    let sub_end = sub_start + sub.len();

    if sub_start >= root_start && sub_end <= root_end {
        let start = sub_start - root_start;
        let end = sub_end - root_start;
        Some((start..end).into())
    } else {
        None
    }
}