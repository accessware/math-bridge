//! What the fuzz targets share.
//!
//! An input is one letter for the notation, one for the options, and then the
//! text. Seeds and crashes can therefore be read, and typed by hand.

use math_bridge::{Notation, Options, Unclosed, braille::BrailleEncoding};

#[path = "../../crates/math-bridge/tests/support/checks.rs"]
pub mod checks;
#[path = "../../crates/math-bridge/tests/support/equivalence.rs"]
pub mod equivalence;

/// The longest text that is tried. Every position in it is mapped to every
/// notation, so long ones are slow, and find nothing that short ones do not.
const MAX_LEN: usize = 400;

/// The letter for each notation, in the order of [`Notation::ALL`].
const LETTERS: &[u8] = b"lmnuaow";

pub fn letter(notation: Notation) -> char {
	let at = Notation::ALL.iter().position(|n| *n == notation).unwrap_or(0);
	char::from(LETTERS[at])
}

/// The notation, the options, and the text of an input, if it is one.
pub fn decode(data: &[u8]) -> Option<(Notation, Options, &str)> {
	let [letter, bits, text @ ..] = data else { return None };
	let notation = Notation::ALL[LETTERS.iter().position(|l| l == letter)?];
	let text = std::str::from_utf8(text).ok().filter(|text| text.len() <= MAX_LEN)?;
	// `@` is none of these, and `A` to `_` are the rest.
	if !(b'@'..=b'_').contains(bits) {
		return None;
	}
	let on = |bit: u8| bits & (1 << bit) != 0;
	let mut options = Options::default();
	options.ueb.grade1 = on(0);
	if on(1) {
		options.latex.unclosed = Unclosed::AsTyped;
		options.asciimath.unclosed = Unclosed::AsTyped;
		options.unicodemath.unclosed = Unclosed::AsTyped;
	}
	if on(2) {
		options.nemeth.output = BrailleEncoding::Ascii;
		options.ueb.output = BrailleEncoding::Ascii;
	}
	options.mathml.xmlns = !on(3);
	options.omml.xmlns = !on(3);
	if on(4) {
		options.limits.max_depth = 3;
	}
	Some((notation, options, text))
}
