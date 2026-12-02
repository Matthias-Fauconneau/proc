use std::{
	fs::File,
	io::{Read, Result},
	ops::Range,
	path::Path,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
	pub id: String,
	pub start: usize,
	pub end: usize,
	pub content: String,
}

/// Maps concatenated module byte spans back to individual source files and local byte offsets.
#[derive(Debug, Clone, Default)]
pub struct SourceMap {
	files: Vec<SourceFile>,
	combined: String,
}

impl SourceMap {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn push(&mut self, id: impl Into<String>, content: String) {
		if !self.combined.is_empty() && !self.combined.ends_with('\n') {
			self.combined.push('\n');
		}
		let start = self.combined.len();
		self.combined.push_str(&content);
		let end = self.combined.len();
		self.files.push(SourceFile {
			id: id.into(),
			start,
			end,
			content,
		});
	}

	pub fn combined(&self) -> &str {
		&self.combined
	}

	pub fn sources(&self) -> impl Iterator<Item = (String, &str)> {
		self.files
			.iter()
			.map(|f| (f.id.clone(), f.content.as_str()))
	}

	/// Resolves a byte span in the concatenated source to `(file_id, local_byte_range)`.
	pub fn resolve(&self, span: Range<usize>) -> (String, Range<usize>) {
		let file = self
			.files
			.iter()
			.find(|f| span.start >= f.start && span.start < f.end)
			.or_else(|| self.files.iter().rfind(|f| span.start >= f.start && span.start <= f.end))
			.or_else(|| self.files.iter().rfind(|f| span.start >= f.start))
			.or_else(|| self.files.first());

		if let Some(file) = file {
			let local_start = span.start.saturating_sub(file.start).min(file.content.len());
			let local_end = span
				.end
				.saturating_sub(file.start)
				.min(file.content.len())
				.max(local_start);
			(file.id.clone(), local_start..local_end)
		} else {
			("<unknown>".to_string(), 0..0)
		}
	}
}

/// Inspects a byte slice for binary characteristics.
fn is_text_buffer(bytes: &[u8]) -> bool {
	// 1. Immediate rejection: presence of null bytes
	if bytes.contains(&0) {
		return false;
	}

	// 2. UTF-8 validation
	match std::str::from_utf8(bytes) {
		Ok(_) => true,
		Err(e) => {
			// If the only error is an incomplete sequence at the very end of our chunk,
			// it's still valid UTF-8 text cut off by buffer size.
			if e.valid_up_to() > 0 && e.error_len().is_none() {
				true
			} else {
				false
			}
		},
	}
}

/// Checks if a file appears to be plain UTF-8 text by inspecting the first chunk.
pub fn is_text_file<P: AsRef<Path>>(path: P) -> Result<bool> {
	let mut file = File::open(path)?;
	let mut buffer = [0u8; 4096];
	let bytes_read = file.read(&mut buffer)?;

	// An empty file can safely be considered text
	if bytes_read == 0 {
		return Ok(true);
	}

	Ok(is_text_buffer(&buffer[..bytes_read]))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn test_source_map_resolve_across_modules() {
		let mut map = SourceMap::new();
		map.push("a.ulam", "fn a() -> int = 1".to_string()); // 0..17, '\n' at 17
		map.push("b.ulam", "fn b() -> int = a()".to_string()); // 18..37

		assert_eq!(map.resolve(3..4), ("a.ulam".to_string(), 3..4));
		assert_eq!(map.resolve(18..20), ("b.ulam".to_string(), 0..2));
		assert_eq!(map.resolve(34..37), ("b.ulam".to_string(), 16..19));
		// Span crossing module boundary clamps to the starting module
		assert_eq!(map.resolve(0..37), ("a.ulam".to_string(), 0..17));
		// EOF of last module
		assert_eq!(map.resolve(37..37), ("b.ulam".to_string(), 19..19));
	}

	#[test]
	fn test_source_map_resolve_with_empty_first_module() {
		let mut map = SourceMap::new();
		map.push("empty.ulam", String::new()); // 0..0
		map.push("main.ulam", "fn main() = 1".to_string()); // 0..13

		assert_eq!(map.resolve(0..2), ("main.ulam".to_string(), 0..2));
		assert_eq!(map.resolve(13..13), ("main.ulam".to_string(), 13..13));
	}
}
