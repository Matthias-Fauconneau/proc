pub use chumsky::span::{SimpleSpan as Span, SimpleSpanned as Spanned};

#[allow(unused)] pub fn nospan<T>(t: T) -> Spanned<T> {
	Spanned::new(t, Span {
		start: 0,
		end: 0,
		context: (),
	})
}
