//! Nemeth symbol tables.
//!
//! Everything here is data: which cells stand for which printed character.
//! The parser reads the tables in one direction and the renderer in the other.
//! Rules that depend on context (when an indicator is needed, where a space
//! goes) are code, in `parser.rs` and `render.rs`.
//!
//! Braille is written in ASCII braille, the form the code book itself is
//! typeset in, so that an entry can be compared with its source by eye. Each
//! entry names the rule of *The Nemeth Braille Code for Mathematics and
//! Science Notation 2022* (BANA) it was taken from. Nothing was entered from
//! memory.

use crate::{braille::Cell, symbols as sym};

/// Numeric indicator (Rule 2, Rule 3). Also the closing indicator of a simple
/// fraction (Rule 13).
pub(crate) const NUMERIC: Cell = Cell::ascii(b'#');
/// Baseline indicator (Rule 14) and multipurpose indicator (Rule 24).
pub(crate) const DOT5: Cell = Cell::ascii(b'"');
/// Superscript level indicator (Rule 14).
pub(crate) const SUPERSCRIPT: Cell = Cell::ascii(b'^');
/// Subscript level indicator (Rule 14). Also the English-letter indicator
/// (Rule 6.3).
pub(crate) const SUBSCRIPT: Cell = Cell::ascii(b';');
/// Capitalization indicator (Rule 5). Also the prefix that turns a fraction
/// indicator into a complex-fraction indicator (Rule 13.5), the
/// mathematical comma (Rule 8.6), and the comma inside a numeral (Rule
/// 8.6.2, Example 8-50).
pub(crate) const DOT6: Cell = Cell::ascii(b',');
/// The factorial sign (Rule 23.9), unspaced from what it applies to.
pub(crate) const FACTORIAL: Cell = Cell::ascii(b'&');
/// Dot 3: the prime (Rule 23.16). Three of them are also the ellipsis
/// (Rule 8.8), which is spaced where primes are not.
pub(crate) const DOT3: Cell = Cell::ascii(b'\'');
/// The contracted comma: a comma, and the space after it if there is one,
/// between items in a superscript or subscript (Rule 14.7).
pub(crate) const CONTRACTED_COMMA: Cell = Cell::ascii(b'[');
/// Decimal point (Rule 3.2), Greek-letter indicator (Rule 6.2), and
/// order-of-radical indicator (Rule 16.3).
pub(crate) const DOTS46: Cell = Cell::ascii(b'.');
/// Opening simple-fraction indicator (Rule 13).
pub(crate) const FRACTION_OPEN: Cell = Cell::ascii(b'?');
/// Horizontal fraction line (Rule 13).
pub(crate) const FRACTION_LINE: Cell = Cell::ascii(b'/');
/// Prefix of the mixed-number fraction indicators and of the slash (Rule 13).
pub(crate) const DOTS456: Cell = Cell::ascii(b'_');
/// Radical sign (Rule 16.1).
pub(crate) const RADICAL: Cell = Cell::ascii(b'>');
/// Index-of-radical indicator (Rule 16.2).
pub(crate) const RADICAL_INDEX: Cell = Cell::ascii(b'<');
/// Termination indicator (Rule 16.1).
pub(crate) const TERMINATION: Cell = Cell::ascii(b']');

/// A printed character and the cells that stand for it.
pub(crate) struct Sign {
	/// The character, as the tree stores it.
	pub(crate) print: &'static str,
	/// The cells, in ASCII braille.
	pub(crate) braille: &'static str,
	/// What the sign is called in messages and segment labels.
	pub(crate) name: &'static str,
}

const fn sign(print: &'static str, braille: &'static str, name: &'static str) -> Sign {
	Sign { print, braille, name }
}

/// Signs of operation: Rule 20, symbol list. They are unspaced (20.1.2).
pub(crate) static OPERATION_SIGNS: &[Sign] = &[
	sign(sym::PLUS, "+", "plus sign"),
	sign(sym::MINUS, "-", "minus sign"),
	// "Plus or Minus" and "Minus or Plus" (Rule 20 list; Examples 20-39, 20-40).
	sign(sym::PLUS_MINUS, "+-", "plus-or-minus sign"),
	sign(sym::MINUS_PLUS, "-+", "minus-or-plus sign"),
	// "Multiplication (times): Cross" and "Dot" (Rule 20 list; Examples 20-41, 20-42).
	sign(sym::TIMES, "@*", "multiplication cross"),
	sign(sym::DOT, "*", "multiplication dot"),
	// "Division: Divided By" (Rule 20 list; Example 20-10).
	sign(sym::DIVIDE, "./", "division sign"),
	// "Slash (per, over, divided by)" (Rule 20 list; Rule 13.3.2, Example 13-10).
	sign(sym::SLASH, "_/", "slash"),
];

/// Signs of comparison: Rule 21, symbol list. A space goes on each side
/// (21.13).
pub(crate) static COMPARISON_SIGNS: &[Sign] = &[
	sign(sym::EQUALS, ".k", "equals sign"),
	// Negation: the cell `/` unspaced before the sign (21.1, Example 21-1).
	sign(sym::NOT_EQUAL, "/.k", "not-equal sign"),
	sign(sym::LESS, "\"k", "less-than sign"),
	sign(sym::GREATER, ".1", "greater-than sign"),
	// "Bar under less than (is less than or equal to)" and the same for
	// greater than (Rule 21 list; Example 21-38).
	sign(sym::LESS_EQUAL, "\"k:", "less-than-or-equal sign"),
	sign(sym::GREATER_EQUAL, ".1:", "greater-than-or-equal sign"),
];

/// Signs of grouping: Rule 19, symbol list (normal size).
pub(crate) static GROUPING_SIGNS: &[Sign] = &[
	sign("(", "(", "left parenthesis"),
	sign(")", ")", "right parenthesis"),
	sign("[", "@(", "left bracket"),
	sign("]", "@)", "right bracket"),
	sign("{", ".(", "left brace"),
	sign("}", ".)", "right brace"),
];

/// The vertical bar (Rule 19 symbol list, Examples 19-26 and 24-19). It is
/// kept out of [`GROUPING_SIGNS`] because the same cell is the left sign and
/// the right one.
pub(crate) static BAR: Sign = sign(sym::BAR, "\\", "vertical bar");

/// The grouping sign, or vertical bar, for a printed delimiter.
pub(crate) fn delimiter_for(print: &str) -> Option<&'static Sign> {
	if print == sym::BAR { Some(&BAR) } else { sign_for(GROUPING_SIGNS, print) }
}

/// The Greek alphabet: lower case, capital, and the letter cell that follows
/// the Greek-letter indicator. Rule 6.1.4.
pub(crate) static GREEK: &[(char, char, u8)] = &[
	('α', 'Α', b'a'),
	('β', 'Β', b'b'),
	('γ', 'Γ', b'g'),
	('δ', 'Δ', b'd'),
	('ϵ', 'Ε', b'e'),
	('ζ', 'Ζ', b'z'),
	('η', 'Η', b':'),
	('θ', 'Θ', b'?'),
	('ι', 'Ι', b'i'),
	('κ', 'Κ', b'k'),
	('λ', 'Λ', b'l'),
	('μ', 'Μ', b'm'),
	('ν', 'Ν', b'n'),
	('ξ', 'Ξ', b'x'),
	('ο', 'Ο', b'o'),
	('π', 'Π', b'p'),
	('ρ', 'Ρ', b'r'),
	('σ', 'Σ', b's'),
	('τ', 'Τ', b't'),
	('υ', 'Υ', b'u'),
	('ϕ', 'Φ', b'f'),
	('χ', 'Χ', b'&'),
	('ψ', 'Ψ', b'y'),
	('ω', 'Ω', b'w'),
];

/// The code book prints epsilon as "ϵ or ε" with one braille symbol, and
/// prints phi as ϕ. Unicode has two code points for each, so both are read
/// as the standard letter. Rule 6.2.2 reserves the alternative-letter
/// indicator for texts that give the two forms different meanings, which
/// this crate cannot know; see `docs/limitations.md`.
pub(crate) fn greek_spelling_variant(c: char) -> char {
	match c {
		'ε' => 'ϵ',
		'φ' => 'ϕ',
		other => other,
	}
}

/// The cell for an ASCII digit.
pub(crate) fn digit_cell(digit: u8) -> Cell {
	debug_assert!(digit.is_ascii_digit());
	Cell::ascii(digit)
}

/// The ASCII digit a cell stands for, if it is a digit cell. Rule 3: the
/// digits use the lower part of the cell.
pub(crate) fn cell_digit(cell: Cell) -> Option<char> {
	let c = cell.to_ascii();
	c.is_ascii_digit().then_some(c)
}

/// The lower-case English letter a cell stands for, if it is a letter cell.
pub(crate) fn cell_letter(cell: Cell) -> Option<char> {
	let c = cell.to_ascii();
	c.is_ascii_uppercase().then(|| c.to_ascii_lowercase())
}

/// The Greek letter a cell stands for after the Greek-letter indicator.
pub(crate) fn cell_greek(cell: Cell, capital: bool) -> Option<char> {
	GREEK.iter().find(|(_, _, b)| Cell::ascii(*b) == cell).map(|&(lower, upper, _)| if capital { upper } else { lower })
}

/// How a letter is written, apart from the English-letter indicator.
pub(crate) struct LetterSpelling {
	/// True for a Greek letter.
	pub(crate) greek: bool,
	/// True for a capital.
	pub(crate) capital: bool,
	/// The letter cell.
	pub(crate) cell: Cell,
}

/// Looks up a letter the renderer was given.
pub(crate) fn letter_spelling(c: char) -> Option<LetterSpelling> {
	if c.is_ascii_alphabetic() {
		let cell = Cell::ascii(c.to_ascii_uppercase() as u8);
		return Some(LetterSpelling { greek: false, capital: c.is_ascii_uppercase(), cell });
	}
	let c = greek_spelling_variant(c);
	GREEK.iter().find_map(|&(lower, upper, b)| {
		(c == lower || c == upper).then(|| LetterSpelling { greek: true, capital: c == upper, cell: Cell::ascii(b) })
	})
}

/// Looks up a sign by its printed character.
pub(crate) fn sign_for(table: &'static [Sign], print: &str) -> Option<&'static Sign> {
	table.iter().find(|s| s.print == print)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::braille::ascii_to_unicode;

	#[test]
	fn tables_have_no_duplicates() {
		for table in [OPERATION_SIGNS, COMPARISON_SIGNS, GROUPING_SIGNS] {
			for (i, a) in table.iter().enumerate() {
				assert!(a.braille.bytes().all(|b| Cell::from_ascii(b as char).is_some()), "{}", a.name);
				for b in &table[i + 1..] {
					assert_ne!(a.print, b.print);
					assert_ne!(a.braille, b.braille);
				}
			}
		}
		for (i, a) in GREEK.iter().enumerate() {
			for b in &GREEK[i + 1..] {
				assert_ne!(a.0, b.0);
				assert_ne!(a.1, b.1);
				assert_ne!(a.2, b.2);
			}
		}
	}

	/// The same signs as MathCAT's Nemeth tests write them (an independent
	/// transcription of the 1972 code book), as a check on the ASCII braille
	/// entered above.
	#[test]
	fn signs_agree_with_mathcat_transcriptions() {
		let unicode = |table: &'static [Sign], print: &str| ascii_to_unicode(sign_for(table, print).unwrap().braille);
		// tests/braille/Nemeth/rules.rs: `num_indicator_9_a_4` (y = 2 sin x).
		assert_eq!(unicode(COMPARISON_SIGNS, "="), "⠨⠅");
		// `num_indicator_9_a_14` (-1) and `non_list_10_4` (parentheses).
		assert_eq!(unicode(OPERATION_SIGNS, sym::MINUS), "⠤");
		assert_eq!(unicode(GROUPING_SIGNS, "("), "⠷");
		assert_eq!(unicode(GROUPING_SIGNS, ")"), "⠾");
	}

	#[test]
	fn letters() {
		let s = letter_spelling('x').unwrap();
		assert!(!s.greek && !s.capital && s.cell == Cell::ascii(b'x'));
		let s = letter_spelling('Σ').unwrap();
		assert!(s.greek && s.capital && s.cell == Cell::ascii(b's'));
		assert!(letter_spelling('ε').unwrap().cell == Cell::ascii(b'e'));
		assert!(letter_spelling('φ').unwrap().cell == Cell::ascii(b'f'));
		assert!(letter_spelling('ϑ').is_none(), "alternative theta is not supported");
		assert!(letter_spelling('é').is_none());
		assert_eq!(cell_greek(Cell::ascii(b'?'), false), Some('θ'));
		assert_eq!(cell_greek(Cell::ascii(b'g'), true), Some('Γ'));
		assert_eq!(cell_greek(Cell::ascii(b'c'), false), None);
		assert_eq!(cell_letter(Cell::ascii(b'k')), Some('k'));
		assert_eq!(cell_letter(Cell::ascii(b'1')), None);
		assert_eq!(cell_digit(Cell::ascii(b'7')), Some('7'));
		assert_eq!(cell_digit(Cell::ascii(b'g')), None);
	}
}
