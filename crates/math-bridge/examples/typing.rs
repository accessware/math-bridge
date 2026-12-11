//! Interactive editing, simulated: an expression is typed one keystroke at
//! a time into a [`Session`], with a correction in the middle, and after
//! every edit the example prints the translation, the state of the input,
//! and where the cursor is in the other notation.
//!
//! ```text
//! cargo run -p math-bridge --example typing
//! ```

use math_bridge::{
	Affinity, DiagnosticClass, Edit, Notation, OffsetUnit, Options, Session, braille::unicode_to_ascii,
	text::convert_offset,
};

/// A keystroke: type some text at the cursor, or delete backwards.
enum Key {
	Type(&'static str),
	Backspace,
	/// Move the cursor back by a number of characters.
	Left(usize),
	/// Move the cursor to the end.
	End,
}

fn status(session: &Session) -> &'static str {
	let parsed = session.parsed();
	if parsed.has(DiagnosticClass::Malformed) {
		"malformed"
	} else if parsed.has(DiagnosticClass::Unsupported) {
		"unsupported"
	} else if parsed.has(DiagnosticClass::Incomplete) {
		"incomplete"
	} else if parsed.has(DiagnosticClass::Ambiguous) {
		"ambiguous"
	} else {
		"complete"
	}
}

/// Marks position `at` (a byte offset) in `text` with a caret.
fn with_cursor(text: &str, at: usize) -> String {
	format!("{}‸{}", &text[..at], &text[at..])
}

fn run(title: &str, from: Notation, to: Notation, keys: &[Key]) {
	println!("== {title} ==\n");
	let mut session = Session::new(from, Options::default());
	// The cursor, as a byte offset into the session's text.
	let mut cursor = 0;

	for key in keys {
		let label = match key {
			Key::Type(text) => {
				session.apply(&Edit::insert(cursor, *text)).expect("the cursor is on a character boundary");
				// The typist's cursor ends up after what was typed.
				cursor += text.len();
				format!("type {text}")
			}
			Key::Backspace => {
				let before = session.text()[..cursor].chars().next_back().map_or(0, char::len_utf8);
				let edit = Edit::delete(cursor - before..cursor);
				session.apply(&edit).expect("the range is on character boundaries");
				cursor -= before;
				"backspace".to_string()
			}
			Key::Left(count) => {
				let chars = convert_offset(session.text(), cursor, OffsetUnit::Utf8, OffsetUnit::Scalar).unwrap_or(0);
				let target = chars.saturating_sub(*count);
				cursor = convert_offset(session.text(), target, OffsetUnit::Scalar, OffsetUnit::Utf8).unwrap_or(0);
				format!("left {count}")
			}
			Key::End => {
				cursor = session.text().len();
				"end".to_string()
			}
		};

		let translation = session.translate(to);
		// The cursor follows the character just typed, so it is attached
		// to the text before it.
		let mapped = translation.to_target(cursor, Affinity::Before).expect("the cursor is within the text");
		println!("{label}");
		println!("  {from}: {}", with_cursor(session.text(), cursor));
		println!("  {to}: {}", with_cursor(translation.text(), mapped.offset));
		if to == Notation::Nemeth {
			println!("  as ASCII braille: {}", unicode_to_ascii(translation.text()));
		}
		println!("  {}", status(&session));
		for diagnostic in translation.diagnostics() {
			println!("    {}: {}", diagnostic.class(), diagnostic.message);
		}
	}
	println!();
}

fn main() {
	use Key::{Backspace, End, Left, Type};

	// The quadratic formula's fraction, typed in Nemeth cell by cell.
	run(
		"Typing braille, reading LaTeX",
		Notation::Nemeth,
		Notation::Latex,
		&[
			Type("⠹"),
			Type("⠤"),
			Type("⠃"),
			Type("⠬"),
			Type("⠤"),
			Type("⠜"),
			Type("⠃"),
			Type("⠘"),
			Type("⠆"),
			Type("⠐"),
			Type("⠤"),
			Type("⠲"),
			Type("⠁"),
			Type("⠉"),
			Type("⠻"),
			Type("⠌"),
			Type("⠆"),
			Type("⠁"),
			Type("⠼"),
		],
	);

	// LaTeX with a mistake that is noticed and fixed: the exponent is
	// typed as 3, the cursor goes back, and it is changed to 2.
	run(
		"Typing LaTeX, reading braille, with a correction",
		Notation::Latex,
		Notation::Nemeth,
		&[
			Type(r"\sqrt"),
			Type("{"),
			Type("x"),
			Type("^"),
			Type("3"),
			Type("+"),
			Type("1"),
			Left(2),
			Backspace,
			Type("2"),
			End,
			Type("}"),
		],
	);
}
