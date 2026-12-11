//! Symbols every notation shares.
//!
//! The tree stores a symbol as its Unicode character, and each notation keeps
//! its own table from that character to its own spelling (`\times`, `⠈⠡`,
//! `&#xD7;`). This module holds what is common to all of them: the canonical
//! characters and what role each plays in a row.
//!
//! The roles matter in two places. Renderers need them for spacing (Nemeth
//! puts a space on each side of a comparison sign and none around an
//! operation sign), and the completeness check needs them to tell `1+` (the
//! plus lacks an operand) from `-1` (a sign needs nothing before it).

/// `+`
pub const PLUS: &str = "+";
/// `−` MINUS SIGN, U+2212. ASCII hyphen-minus is normalised to this.
pub const MINUS: &str = "\u{2212}";
/// `±` PLUS-MINUS SIGN, U+00B1.
pub const PLUS_MINUS: &str = "\u{00B1}";
/// `∓` MINUS-OR-PLUS SIGN, U+2213.
pub const MINUS_PLUS: &str = "\u{2213}";
/// `×` MULTIPLICATION SIGN, U+00D7.
pub const TIMES: &str = "\u{00D7}";
/// `⋅` DOT OPERATOR, U+22C5. MIDDLE DOT U+00B7 is normalised to this.
pub const DOT: &str = "\u{22C5}";
/// `÷` DIVISION SIGN, U+00F7.
pub const DIVIDE: &str = "\u{00F7}";
/// `/` SOLIDUS, written on the line between two expressions.
pub const SLASH: &str = "/";
/// `=`
pub const EQUALS: &str = "=";
/// `<`
pub const LESS: &str = "<";
/// `>`
pub const GREATER: &str = ">";
/// `≤` LESS-THAN OR EQUAL TO, U+2264.
pub const LESS_EQUAL: &str = "\u{2264}";
/// `≥` GREATER-THAN OR EQUAL TO, U+2265.
pub const GREATER_EQUAL: &str = "\u{2265}";
/// `≠` NOT EQUAL TO, U+2260.
pub const NOT_EQUAL: &str = "\u{2260}";

/// The role an operator character plays in a row.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum OperatorClass {
	/// `+ − ± ∓`: stands between two operands, or before one as a sign.
	Sign,
	/// `× ⋅ ÷ /`: stands between two operands.
	Operation,
	/// `= < > ≤ ≥ ≠`: stands between two expressions.
	Comparison,
	/// An opening delimiter that is not paired into a group.
	Open,
	/// A closing delimiter that is not paired into a group.
	Close,
	/// An invisible operator (U+2061 to U+2064). It has no printed form.
	Invisible,
	/// Anything else.
	Other,
}

/// The role of `op`. Characters this crate does not know are
/// [`OperatorClass::Other`].
pub fn operator_class(op: &str) -> OperatorClass {
	match op {
		PLUS | MINUS | PLUS_MINUS | MINUS_PLUS => OperatorClass::Sign,
		TIMES | DOT | DIVIDE | SLASH => OperatorClass::Operation,
		EQUALS | LESS | GREATER | LESS_EQUAL | GREATER_EQUAL | NOT_EQUAL => OperatorClass::Comparison,
		"(" | "[" | "{" => OperatorClass::Open,
		")" | "]" | "}" => OperatorClass::Close,
		"\u{2061}" | "\u{2062}" | "\u{2063}" | "\u{2064}" => OperatorClass::Invisible,
		_ => OperatorClass::Other,
	}
}

/// Maps the alternative spellings of an operator to the canonical character
/// the tree uses, and returns anything else unchanged.
pub fn canonical_operator(op: &str) -> &str {
	match op {
		"-" => MINUS,
		"\u{00B7}" => DOT,
		"\u{2215}" => SLASH,
		"\u{2A7D}" => LESS_EQUAL,
		"\u{2A7E}" => GREATER_EQUAL,
		other => other,
	}
}

/// True for `(`, `[`, and `{`.
pub fn is_open_delimiter(s: &str) -> bool {
	operator_class(s) == OperatorClass::Open
}

/// True for `)`, `]`, and `}`.
pub fn is_close_delimiter(s: &str) -> bool {
	operator_class(s) == OperatorClass::Close
}

/// True if `text` is a numeral this crate can translate: ASCII digits with at
/// most one decimal point, and at least one digit.
pub fn is_plain_number(text: &str) -> bool {
	let mut digits = 0;
	let mut points = 0;
	for b in text.bytes() {
		match b {
			b'0'..=b'9' => digits += 1,
			b'.' => points += 1,
			_ => return false,
		}
	}
	digits > 0 && points <= 1
}

/// The one character of `text`, if it is exactly one character long.
pub fn single_char(text: &str) -> Option<char> {
	let mut chars = text.chars();
	let c = chars.next()?;
	chars.next().is_none().then_some(c)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn classes() {
		assert_eq!(operator_class("+"), OperatorClass::Sign);
		assert_eq!(operator_class(MINUS), OperatorClass::Sign);
		assert_eq!(operator_class("-"), OperatorClass::Other, "hyphen-minus must be canonicalised first");
		assert_eq!(operator_class(canonical_operator("-")), OperatorClass::Sign);
		assert_eq!(operator_class(TIMES), OperatorClass::Operation);
		assert_eq!(operator_class(NOT_EQUAL), OperatorClass::Comparison);
		assert_eq!(operator_class("("), OperatorClass::Open);
		assert_eq!(operator_class("}"), OperatorClass::Close);
		assert_eq!(operator_class("\u{2062}"), OperatorClass::Invisible);
		assert_eq!(operator_class("!"), OperatorClass::Other);
	}

	#[test]
	fn plain_numbers() {
		for ok in ["0", "12", "3.14", ".5", "3."] {
			assert!(is_plain_number(ok), "{ok}");
		}
		for bad in ["", ".", "1.2.3", "1,000", "-1", "１", "1e5"] {
			assert!(!is_plain_number(bad), "{bad}");
		}
	}

	#[test]
	fn single() {
		assert_eq!(single_char("x"), Some('x'));
		assert_eq!(single_char("α"), Some('α'));
		assert_eq!(single_char(""), None);
		assert_eq!(single_char("xy"), None);
	}
}
