use std::{path::Path, io::{Read, Result}, fs::File};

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
