//! What the fuzz targets share.
//!
//! An input is one letter for the notation, one for the options, and then the text. Seeds and crashes can therefore be read, and typed by hand.

use editing::TypedEdit;
use mathbridge::{Notation, Options, Unclosed, braille::BrailleEncoding};

#[path = "../../crates/mathbridge/tests/support/checks.rs"]
pub mod checks;
#[path = "../../crates/mathbridge/tests/support/editing.rs"]
pub mod editing;
#[path = "../../crates/mathbridge/tests/support/equivalence.rs"]
pub mod equivalence;

/// The longest text that is tried. Every position in it is mapped to every notation, so long ones are slow, and find nothing that short ones do not.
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

/// The print notations an editing input can have, by letter.
const PRINT_LETTERS: &[(u8, Notation)] =
	&[(b'l', Notation::Latex), (b'a', Notation::AsciiMath), (b'w', Notation::UnicodeMath), (b'm', Notation::MathMl)];

/// The braille code, the print notation, the print to start from, and the edits of an editing input, if it is one.
///
/// It is a letter for the braille code (`n` or `u`), one for the print (`l`, `a`, `w`, or `m`), and the print, and then one line for each edit: `b` or `p` for the braille or the print, a character whose code says where (from 0 at the start to 255 at the end), a digit for how many characters are deleted, and what is typed. So `nlx+1\nb\u{ff}0+y` starts from `x+1` and types `+y` at the end of its Nemeth. Braille is typed as ASCII braille.
pub fn decode_edits(data: &[u8]) -> Option<(Notation, Notation, &str, Vec<TypedEdit>)> {
	let [code, print, rest @ ..] = data else { return None };
	let braille = match code {
		b'n' => Notation::Nemeth,
		b'u' => Notation::Ueb,
		_ => return None,
	};
	let print = PRINT_LETTERS.iter().find(|(letter, _)| letter == print)?.1;
	let rest = std::str::from_utf8(rest).ok().filter(|text| text.len() <= MAX_LEN)?;
	let mut lines = rest.split('\n');
	let start = lines.next()?;
	let mut edits = Vec::new();
	for line in lines {
		let mut chars = line.chars();
		let on_braille = match chars.next()? {
			'b' => true,
			'p' => false,
			_ => return None,
		};
		let at = f64::from(u8::try_from(u32::from(chars.next()?)).unwrap_or(u8::MAX)) / 255.0;
		let delete = chars.next()?.to_digit(10)? as usize;
		let typed = chars.as_str();
		let insert = if on_braille { mathbridge::braille::ascii_to_unicode(typed) } else { typed.to_string() };
		edits.push(TypedEdit { braille: on_braille, at, delete, insert });
	}
	Some((braille, print, start, edits))
}
