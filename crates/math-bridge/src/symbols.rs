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
/// `′` PRIME, U+2032. In the tree a prime is a superscript, as in TeX:
/// `x′` is a [`Scripts`](crate::NodeKind::Scripts) node whose superscript
/// begins with it, and `x′²` has the superscript `′2`.
pub const PRIME: &str = "\u{2032}";
/// `″` DOUBLE PRIME, U+2033, as MathML may give it. Parsers of other
/// notations give two [`PRIME`]s.
pub const DOUBLE_PRIME: &str = "\u{2033}";
/// `‴` TRIPLE PRIME, U+2034.
pub const TRIPLE_PRIME: &str = "\u{2034}";
/// `!` FACTORIAL, written after what it applies to.
pub const FACTORIAL: &str = "!";
/// `…` HORIZONTAL ELLIPSIS, U+2026, which stands for terms left out.
pub const ELLIPSIS: &str = "\u{2026}";
/// `⋯` MIDLINE HORIZONTAL ELLIPSIS, U+22EF. Nemeth writes it as it writes
/// [`ELLIPSIS`] (Rule 8.8), so it does not survive a trip through braille.
pub const MIDLINE_ELLIPSIS: &str = "\u{22EF}";
/// `|` VERTICAL LINE. A pair of them is a [`Group`](crate::NodeKind::Group)
/// that opens and closes with it, as in an absolute value. One on its own is
/// an operator, and is not supported in braille.
pub const BAR: &str = "|";
/// `,` used as a mark of punctuation between items. A comma inside a
/// numeral (`1,000`) is part of the numeral, not an operator.
pub const COMMA: &str = ",";

/// The function names the tree knows: an [`Identifier`] whose text is one
/// of these is a function name, written upright in print, and not a
/// letter.
///
/// They are the abbreviated function names in the list at the head of Rule
/// 18 of the Nemeth Code that LaTeX has a command for and typesets with
/// ordinary subscripts and superscripts, together with `arcsin`, `arccos`,
/// and `arctan`, which the code writes as `arc` joined to the name that
/// follows (Rule 18.4.2). Names that take limits underneath (`lim`, `max`,
/// and the like) are left out until modified expressions are supported.
///
/// [`Identifier`]: crate::NodeKind::Identifier
pub const FUNCTION_NAMES: &[&str] = &[
	"arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "exp", "ln", "log", "sec", "sin", "sinh",
	"tan", "tanh",
];

/// True if `text` is one of [`FUNCTION_NAMES`].
pub fn is_function_name(text: &str) -> bool {
	FUNCTION_NAMES.contains(&text)
}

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
	/// `,`: a mark of punctuation that separates items. It needs nothing
	/// on either side, and it is not an operand.
	Separator,
	/// `!`: written after an operand, and ending one.
	Postfix,
	/// `…` and `⋯`: terms left out. It takes the place of an operand.
	Ellipsis,
	/// `′`, `″`, and `‴`: primes, which mark what they follow.
	Prime,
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
		COMMA => OperatorClass::Separator,
		FACTORIAL => OperatorClass::Postfix,
		ELLIPSIS | MIDLINE_ELLIPSIS => OperatorClass::Ellipsis,
		PRIME | DOUBLE_PRIME | TRIPLE_PRIME => OperatorClass::Prime,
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
		"'" => PRIME,
		other => other,
	}
}

/// How many primes `op` is: 1 for `′`, 2 for `″`, 3 for `‴`, and 0 for
/// anything else.
pub fn prime_count(op: &str) -> usize {
	match op {
		PRIME => 1,
		DOUBLE_PRIME => 2,
		TRIPLE_PRIME => 3,
		_ => 0,
	}
}

/// The primes a superscript begins with: how many items they take up.
pub fn leading_primes(script: &[crate::Node]) -> usize {
	script.iter().take_while(|n| matches!(&n.kind, crate::NodeKind::Operator(op) if prime_count(op) > 0)).count()
}

/// True if `node` is a row of primes and nothing else.
pub(crate) fn is_primes(node: &crate::Node) -> bool {
	node.row_items().is_some_and(|items| !items.is_empty() && leading_primes(items) == items.len())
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

/// True if `text` is a numeral as [`is_plain_number`] has it, or one whose
/// whole part is also grouped by commas: every comma stands between two
/// digits and before the decimal point, as in `1,000,000` and `12,345.5`.
pub fn is_grouped_number(text: &str) -> bool {
	let bytes = text.as_bytes();
	let digit_at = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
	let whole_part = text.find('.').unwrap_or(text.len());
	let commas_group_the_whole_part = bytes
		.iter()
		.enumerate()
		.all(|(i, &b)| b != b',' || (i > 0 && i < whole_part && digit_at(i - 1) && digit_at(i + 1)));
	commas_group_the_whole_part && is_plain_number(&text.replace(',', ""))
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
		assert_eq!(operator_class("!"), OperatorClass::Postfix);
		assert_eq!(operator_class("…"), OperatorClass::Ellipsis);
		assert_eq!(operator_class(";"), OperatorClass::Other);
		assert_eq!(operator_class(","), OperatorClass::Separator);
	}

	#[test]
	fn function_names() {
		assert!(is_function_name("sin"));
		assert!(is_function_name("arctan"));
		assert!(!is_function_name("Sin"));
		assert!(!is_function_name("lim"), "limits underneath are not supported yet");
		assert!(!is_function_name("s"));
		assert!(!is_function_name(""));
		for (i, a) in FUNCTION_NAMES.iter().enumerate() {
			assert!(a.bytes().all(|b| b.is_ascii_lowercase()), "{a}");
			assert!(!FUNCTION_NAMES[i + 1..].contains(a), "{a} is listed twice");
		}
	}

	#[test]
	fn grouped_numbers() {
		for ok in ["0", "3.14", ".5", "1,000", "1,000,000", "12,345.5", "1,2"] {
			assert!(is_grouped_number(ok), "{ok}");
		}
		for bad in ["", ",", "1,", ",1", "1,,2", "1.,2", "1,.2", "1.5,000", "1.2.3", "1 000", "-1,000"] {
			assert!(!is_grouped_number(bad), "{bad}");
		}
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
