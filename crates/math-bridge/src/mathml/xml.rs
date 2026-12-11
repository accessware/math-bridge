//! A tolerant XML tokenizer.
//!
//! It cuts text into tags and the text between them and never fails. Markup
//! that the end of the input cuts short is a [`Token::Partial`]; a `<` that
//! begins nothing is a [`Token::Stray`]. Every byte of the input belongs to
//! exactly one token.
//!
//! All the delimiters it looks for are ASCII, so slicing at the positions it
//! finds is always on a character boundary.

use crate::text::Span;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Token<'a> {
	/// `<name ...>` or `<name .../>`.
	Start {
		/// The name as written, with any namespace prefix.
		name: &'a str,
		/// Everything between the name and the closing `>` or `/>`.
		attributes: &'a str,
		self_closing: bool,
	},
	/// `</name>`.
	End { name: &'a str },
	/// Text between tags, with character references not yet decoded.
	Text(&'a str),
	/// A comment, processing instruction, or declaration.
	Ignorable,
	/// A CDATA section. Unlike a comment it holds character data, so it
	/// cannot be passed over in silence.
	CData,
	/// Markup cut off by the end of the input.
	Partial,
	/// A `<` that does not begin a tag, or a tag broken off by another `<`.
	Stray,
}

fn is_name_start(b: u8) -> bool {
	b.is_ascii_alphabetic() || b == b'_' || b == b':' || b >= 0x80
}

fn is_name_byte(b: u8) -> bool {
	is_name_start(b) || b.is_ascii_digit() || b == b'-' || b == b'.'
}

pub(super) fn tokenize(text: &str) -> Vec<(Token<'_>, Span)> {
	let bytes = text.as_bytes();
	let mut tokens = Vec::new();
	let mut i = 0;
	while i < bytes.len() {
		let rest = &text[i..];
		let (token, len) = if bytes[i] != b'<' {
			let len = rest.find('<').unwrap_or(rest.len());
			(Token::Text(&rest[..len]), len)
		} else if let Some(comment) = rest.strip_prefix("<!--") {
			match comment.find("-->") {
				Some(k) => (Token::Ignorable, 4 + k + 3),
				None => (Token::Partial, rest.len()),
			}
		} else if rest.starts_with("<?") {
			match rest.find("?>") {
				Some(k) => (Token::Ignorable, k + 2),
				None => (Token::Partial, rest.len()),
			}
		} else if rest.starts_with("<![CDATA[") {
			match rest.find("]]>") {
				Some(k) => (Token::CData, k + 3),
				None => (Token::Partial, rest.len()),
			}
		} else if rest.starts_with("<!") {
			match rest.find('>') {
				Some(k) => (Token::Ignorable, k + 1),
				None => (Token::Partial, rest.len()),
			}
		} else {
			tag(rest)
		};
		tokens.push((token, Span::new(i, i + len)));
		i += len;
	}
	tokens
}

/// The tag at the start of `rest`, which begins with `<`, and its length.
fn tag(rest: &str) -> (Token<'_>, usize) {
	let bytes = rest.as_bytes();
	let closing = bytes.get(1) == Some(&b'/');
	let name_start = if closing { 2 } else { 1 };
	match bytes.get(name_start) {
		None => return (Token::Partial, rest.len()),
		Some(&b) if !is_name_start(b) => return (Token::Stray, 1),
		Some(_) => {}
	}
	let name_len = bytes[name_start..].iter().take_while(|b| is_name_byte(**b)).count();
	let name_end = name_start + name_len;
	let name = &rest[name_start..name_end];

	// Find the closing `>`, which does not count inside a quoted attribute
	// value.
	let mut quote = None;
	let mut k = name_end;
	loop {
		let Some(&b) = bytes.get(k) else { return (Token::Partial, rest.len()) };
		match quote {
			Some(q) if b == q => quote = None,
			Some(_) => {}
			None => match b {
				b'"' | b'\'' => quote = Some(b),
				b'>' => break,
				b'<' => return (Token::Stray, k),
				_ => {}
			},
		}
		k += 1;
	}
	if closing {
		return (Token::End { name }, k + 1);
	}
	let inner = rest[name_end..k].trim_end();
	match inner.strip_suffix('/') {
		Some(attributes) => (Token::Start { name, attributes, self_closing: true }, k + 1),
		None => (Token::Start { name, attributes: inner, self_closing: false }, k + 1),
	}
}

/// The name without its namespace prefix.
pub(super) fn local_name(name: &str) -> &str {
	name.rsplit(':').next().unwrap_or(name)
}

/// The value of attribute `wanted` in the attribute text of a start tag,
/// with character references not decoded.
pub(super) fn attribute<'a>(attributes: &'a str, wanted: &str) -> Option<&'a str> {
	let mut rest = attributes;
	loop {
		rest = rest.trim_start();
		let name_len = rest.bytes().take_while(|b| is_name_byte(*b)).count();
		if name_len == 0 {
			return None;
		}
		let name = &rest[..name_len];
		rest = rest[name_len..].trim_start();
		let Some(after_equals) = rest.strip_prefix('=') else { continue };
		rest = after_equals.trim_start();
		let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
		let value_len = rest[1..].find(quote)?;
		let value = &rest[1..1 + value_len];
		if local_name(name) == wanted {
			return Some(value);
		}
		rest = &rest[1 + value_len + 1..];
	}
}

/// True if `text` is exactly one well-formed element: its tags balance by
/// name and nothing is cut off or stray.
pub(super) fn is_one_element(text: &str) -> bool {
	let tokens = tokenize(text);
	let mut open: Vec<&str> = Vec::new();
	for (i, (token, _)) in tokens.iter().enumerate() {
		match *token {
			Token::Start { name, self_closing, .. } => {
				if open.is_empty() && i != 0 {
					return false;
				}
				if !self_closing {
					open.push(name);
				} else if open.is_empty() && i + 1 != tokens.len() {
					return false;
				}
			}
			Token::End { name } => {
				if open.pop() != Some(name) {
					return false;
				}
				if open.is_empty() && i + 1 != tokens.len() {
					return false;
				}
			}
			Token::Text(_) | Token::Ignorable => {
				if open.is_empty() {
					return false;
				}
			}
			Token::Partial | Token::Stray | Token::CData => return false,
		}
	}
	open.is_empty() && !tokens.is_empty()
}

#[cfg(test)]
mod tests {
	use super::*;

	fn kinds(text: &str) -> Vec<Token<'_>> {
		let tokens = tokenize(text);
		let mut at = 0;
		for (_, span) in &tokens {
			assert_eq!(span.start, at, "tokens must cover the text");
			assert!(span.end > span.start);
			at = span.end;
		}
		assert_eq!(at, text.len());
		tokens.into_iter().map(|(t, _)| t).collect()
	}

	#[test]
	fn well_formed() {
		assert_eq!(
			kinds(r#"<m:mi mathvariant="bold">x</m:mi><mrow/>"#),
			[
				Token::Start { name: "m:mi", attributes: r#" mathvariant="bold""#, self_closing: false },
				Token::Text("x"),
				Token::End { name: "m:mi" },
				Token::Start { name: "mrow", attributes: "", self_closing: true },
			]
		);
		assert_eq!(kinds("<!-- a > b --><?xml version='1.0'?><!DOCTYPE math>"), [Token::Ignorable; 3]);
		assert_eq!(
			kinds(r#"<mo fence=">">"#),
			[Token::Start { name: "mo", attributes: r#" fence=">""#, self_closing: false }]
		);
	}

	#[test]
	fn cut_off_and_broken() {
		assert_eq!(kinds("<"), [Token::Partial]);
		assert_eq!(kinds("</"), [Token::Partial]);
		assert_eq!(kinds("<mfr"), [Token::Partial]);
		assert_eq!(
			kinds("<mi>x</m"),
			[Token::Start { name: "mi", attributes: "", self_closing: false }, Token::Text("x"), Token::Partial]
		);
		assert_eq!(kinds("<!-- never ends"), [Token::Partial]);
		// A CDATA section may contain `>`, and is not a comment.
		assert_eq!(kinds("<![CDATA[a > b]]><mi/>").first(), Some(&Token::CData));
		assert_eq!(kinds("<![CDATA[never ends"), [Token::Partial]);
		assert_eq!(kinds(r#"<mi a="1"#), [Token::Partial]);
		assert_eq!(kinds("a < b"), [Token::Text("a "), Token::Stray, Token::Text(" b")]);
		assert_eq!(kinds("<3"), [Token::Stray, Token::Text("3")]);
		assert_eq!(kinds("<mi<mn>"), [Token::Stray, Token::Start { name: "mn", attributes: "", self_closing: false }]);
	}

	#[test]
	fn attributes() {
		let text = r#" linethickness = "0" m:bevelled='true' flag other="x""#;
		assert_eq!(attribute(text, "linethickness"), Some("0"));
		assert_eq!(attribute(text, "bevelled"), Some("true"));
		assert_eq!(attribute(text, "other"), Some("x"));
		assert_eq!(attribute(text, "missing"), None);
		assert_eq!(attribute(r#" a="unterminated"#, "a"), None);
	}

	#[test]
	fn one_element() {
		assert!(is_one_element("<mtext>hi</mtext>"));
		assert!(is_one_element("<mspace/>"));
		assert!(is_one_element("<a><b/><c>x</c></a>"));
		assert!(!is_one_element(""));
		assert!(!is_one_element("text"));
		assert!(!is_one_element("<a></b>"));
		assert!(!is_one_element("<a>"));
		assert!(!is_one_element("<a/><b/>"));
		assert!(!is_one_element("<a></a>x"));
		assert!(!is_one_element("<a"));
	}
}
