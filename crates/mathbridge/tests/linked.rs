//! Two texts of one expression, either of which is edited.

use Notation::{AsciiMath, Latex, Nemeth, Ueb};
use mathbridge::{Change, Linked, Notation, Options, Side, braille::Cell, text::convert_offset};

const BRAILLE: Side = Side::First;
const PRINT: Side = Side::Second;

/// ASCII braille as Unicode braille.
fn cells(ascii: &str) -> String {
	ascii.chars().map(|c| Cell::from_ascii(c).expect("ASCII braille").to_unicode()).collect()
}

fn with_print(code: Notation, print: &str) -> Linked {
	let mut linked = Linked::new(code, Latex, Options::default());
	linked.set_text(PRINT, print);
	linked
}

/// Starts with `print`, replaces `from` in its braille by `to`, and gives what that makes of the print.
fn edit_braille(code: Notation, print: &str, from: &str, to: &str) -> (Change, String) {
	let mut linked = with_print(code, print);
	let braille = linked.text(BRAILLE).to_string();
	assert!(braille.contains(&cells(from)), "{braille} has no {}", cells(from));
	let change = linked.set_text(BRAILLE, &braille.replacen(&cells(from), &cells(to), 1));
	(change, linked.text(PRINT).to_string())
}

#[test]
fn the_spelling_of_the_other_text_is_kept() {
	for (print, from, to, expected) in [
		(r"\dfrac{1}{2} + x", "x", "y", r"\dfrac{1}{2} + y"),
		(r"\dfrac{1}{2} + x", "1/", "3/", r"\dfrac{3}{2} + x"),
		(r"\left( x \right)", "x", "x+y", r"\left( x+y \right)"),
		(r"a \leq b", "b", "c", r"a \leq c"),
		(r"\varepsilon + x", "x", "y", r"\varepsilon + y"),
		(r"x^{2}", "2", "23", r"x^{23}"),
		(r"x^{2} + 1", "1", "4", r"x^{2} + 4"),
		(r"x + 1", "x", "xy", r"xy + 1"),
		(r"x + y + z", "+y", "", r"x + z"),
		(r"x = 90^\circ", "#90^.*", "#90^.*\"y", r"x = 90^\circ y"),
		(r"x = 90^\circ", ".*", "y.*", r"x = 90^{y\circ}"),
	] {
		assert_eq!(edit_braille(Nemeth, print, from, to), (Change::Merged, expected.to_string()), "{print}");
	}
}

#[test]
fn the_end_can_be_deleted_and_typed_again() {
	let mut linked = with_print(Nemeth, "a + x");
	linked.set_text(BRAILLE, &cells("a+"));
	assert_eq!(linked.text(PRINT), "a + ");
	linked.set_text(BRAILLE, &cells("a+y"));
	assert_eq!(linked.text(PRINT), "a + y");
}

#[test]
fn what_braille_cannot_say_stays_in_the_print() {
	let (change, print) = edit_braille(Nemeth, r"2\,x", "x", "x+1");
	assert_eq!((change, print.as_str()), (Change::Merged, r"2\,x+1"));
	let (change, print) = edit_braille(Nemeth, r"2\,x", "x", "y");
	assert_eq!((change, print.as_str()), (Change::Merged, r"2\,y"));
}

#[test]
fn a_typeface_keeps_its_spelling() {
	let (change, print) = edit_braille(Nemeth, r"x\in\mathbb{R}", "x", "y");
	assert_eq!((change, print.as_str()), (Change::Merged, r"y\in\mathbb{R}"));
	let (change, print) = edit_braille(Nemeth, r"\boldsymbol{v}+w", "w", "_;w");
	assert_eq!((change, print.as_str()), (Change::Merged, r"\boldsymbol{v}+\mathbf{w}"));
	let (change, print) = edit_braille(Ueb, r"\mathbf{AB}", ",b", ",c");
	assert_eq!((change, print.as_str()), (Change::Merged, r"\mathbf{AC}"));
}

#[test]
fn an_unfinished_expression_stays_unfinished() {
	let mut linked = Linked::new(Nemeth, Latex, Options::default());
	for (braille, print) in [("?", r"\frac{}"), ("?1", r"\frac{1}"), ("?1/", r"\frac{1}{"), ("?1/2", r"\frac{1}{2")] {
		linked.set_text(BRAILLE, &cells(braille));
		assert_eq!(linked.text(PRINT), print);
	}
	// The other one changes the numerator. The fraction is still open.
	linked.set_text(PRINT, r"\frac{3}{2");
	assert_eq!(linked.text(BRAILLE), cells("?3/2"));
	linked.set_text(BRAILLE, &cells("?3/2#"));
	assert_eq!(linked.text(PRINT), r"\frac{3}{2}");

	// UnicodeMath too: a radical open in the braille is open in the print.
	let mut linked = Linked::new(Nemeth, Notation::UnicodeMath, Options::default());
	linked.set_text(BRAILLE, &cells(">x"));
	assert_eq!(linked.text(PRINT), "√(x");
	linked.set_text(BRAILLE, &cells(">x]"));
	assert_eq!(linked.text(PRINT), "√x");
}

#[test]
fn an_edit_that_says_nothing_new_leaves_the_other_text_alone() {
	let mut linked = with_print(Nemeth, "x+1");
	assert_eq!(linked.set_text(PRINT, "x + 1"), Change::None);
	assert_eq!(linked.set_text(PRINT, "x + {1}"), Change::None);
	assert_eq!(linked.text(BRAILLE), cells("x+1"));
}

#[test]
fn braille_keeps_its_own_spelling_too() {
	// The indicators of a radical that is written with one nobody needs.
	let mut linked = Linked::new(Ueb, Latex, Options::default());
	linked.set_text(BRAILLE, &cells(";;;x;9#b;'"));
	let before = linked.text(BRAILLE).to_string();
	assert_eq!(linked.text(PRINT), "x^2");
	assert_eq!(linked.set_text(PRINT, "x^{2}"), Change::None);
	assert_eq!(linked.text(BRAILLE), before);
}

#[test]
fn typing_one_character_at_a_time_gives_the_translation() {
	let options = Linked::new(Nemeth, Latex, Options::default()).options().clone();
	for (code, print) in [
		(Nemeth, r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}"),
		(Ueb, r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}"),
		(Nemeth, r"\sum_{k=1}^n k = \frac{\frac{1}{2}}{3}"),
		(Ueb, r"\lim_{x\to0} \frac{\sin x}{x}"),
	] {
		let mut linked = Linked::new(code, Latex, Options::default());
		for end in 1..=print.len() {
			linked.set_text(PRINT, &print[..end]);
		}
		let expected = mathbridge::translate(print, Latex, code, &options);
		assert_eq!(linked.text(BRAILLE), expected.text());
	}
}

#[test]
fn a_cursor_goes_to_the_same_place_in_the_other_text() {
	let linked = with_print(Nemeth, r"\dfrac{1}{2} + x");
	// ?1/2#+x
	for (cell, byte) in [(1, 7), (2, 8), (3, 10), (4, 11), (5, 12)] {
		let offset =
			convert_offset(linked.text(BRAILLE), cell, mathbridge::OffsetUnit::Scalar, mathbridge::OffsetUnit::Utf8);
		let there = linked.locate(BRAILLE, offset.unwrap()).unwrap();
		assert_eq!(there.offset, byte, "cell {cell}");
		let back = linked.locate(PRINT, byte).unwrap();
		assert_eq!(Some(back.offset), offset, "byte {byte}");
	}
	assert!(linked.locate(PRINT, 99).is_err());
}

#[test]
fn a_cursor_lands_where_typing_makes_sense() {
	// After the sign that opens a fraction or a radical, and in an empty one.
	for (braille, cell, print, byte) in [
		("?1/2#", 1, r"\frac{1}{2}", 6),
		("?/2#", 1, r"\frac{}{2}", 6),
		("?1/2#", 3, r"\frac{1}{2}", 9),
		(">x]", 1, r"\sqrt{x}", 6),
		("<3>x]", 1, r"\sqrt[3]{x}", 6),
		("x^2", 2, "x^2", 2),
		("#12", 1, "12", 0),
		("#12", 2, "12", 1),
	] {
		let mut linked = Linked::new(Nemeth, Latex, Options::default());
		linked.set_text(BRAILLE, &cells(braille));
		assert_eq!(linked.text(PRINT), print);
		assert_eq!(linked.locate(BRAILLE, cell * 3).unwrap().offset, byte, "cell {cell} of {braille}");
	}
}

#[test]
fn texts_are_restored_if_they_agree() {
	let mut linked = Linked::new(Nemeth, Latex, Options::default());
	assert_eq!(linked.restore(&cells("?1/2#"), r"\dfrac{1}{2}"), Change::None);
	assert_eq!(linked.text(PRINT), r"\dfrac{1}{2}");
	assert_eq!(linked.restore(&cells("?1/2#"), r"\dfrac{1}{3}"), Change::Rewritten);
	assert_eq!(linked.text(PRINT), r"\frac{1}{2}");
}

/// Whatever is done to either text, the two go on saying the same.
#[test]
fn the_texts_agree_after_any_edits() {
	let snippets: [(Notation, &[&str]); 4] = [
		(
			Latex,
			&[
				"x",
				"1",
				"+",
				r"\frac{",
				"}{",
				"}",
				"{",
				"^",
				"_",
				r"\sqrt{",
				" ",
				"(",
				")",
				r"\mathbb",
				r"\le ",
				r"\sin ",
				r"\mathbf{",
			],
		),
		(Nemeth, &["x", "1", "+", "?", "/", "#", "^", "\"", ">", "]", "(", ")", " ", ";", ",", "@", "_;", ",_"]),
		(
			Ueb,
			&["x", "#a", "\"6", "(", "./", ")", ";9", "%", "+", "\"<", "\">", " ", ";;;", "<", ">", ",", "^2", "@#2"],
		),
		(AsciiMath, &["x", "1", "+", "/", "(", ")", "^", "_", "sqrt", " ", "<=", "sin", "|", "2", "y", "="]),
	];
	let mut random = 12345u64;
	let mut next = |below: usize| {
		random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
		(random >> 33) as usize % below
	};
	for round in 0..300 {
		let (first, second) = [(1, 0), (2, 0), (1, 3), (2, 3), (1, 2)][round % 5];
		let mut linked = Linked::new(snippets[first].0, snippets[second].0, Options::default());
		for _ in 0..12 {
			let (side, at) = if next(2) == 0 { (Side::First, first) } else { (Side::Second, second) };
			let (notation, choices) = snippets[at];
			let snippet = choices[next(choices.len())];
			let snippet = if matches!(notation, Nemeth | Ueb) { cells(snippet) } else { snippet.to_string() };
			let mut text: Vec<char> = linked.text(side).chars().collect();
			let start = next(text.len() + 1);
			let end = if next(3) == 0 { (start + next(3)).min(text.len()) } else { start };
			text.splice(start..end, snippet.chars());
			let text: String = text.into_iter().collect();
			let before = linked.text(side.other()).to_string();
			let change = linked.set_text(side, &text);
			assert_eq!(linked.text(side), text, "what was typed is kept");
			if change == Change::None {
				// This says nothing that the other text has to follow, though that may have things of its own which cannot be said here.
				assert_eq!(linked.text(side.other()), before);
				continue;
			}

			let (this, that) = (linked.parsed(side), linked.parsed(side.other()));
			let options = linked.options();
			let translation = this.render(that.notation, options).text().to_string();
			let read = mathbridge::parse(&translation, that.notation, options);
			let back = that.render(this.notation, options);
			let agree = [this.notation, that.notation]
				.iter()
				.any(|n| read.render(*n, options).text() == that.render(*n, options).text())
				|| back.diagnostics.iter().all(|d| {
					d.class() == mathbridge::DiagnosticClass::Ambiguous
						|| d.code == mathbridge::DiagnosticCode::ReadOtherwise
				}) && mathbridge::parse(back.text(), this.notation, options).tree().same_structure(this.tree());
			assert!(agree, "{:?} and {:?}, where {:?} was expected", this.source(), that.source(), translation);
			for offset in (0..=text.len()).filter(|&i| text.is_char_boundary(i)) {
				let there = linked.locate(side, offset).unwrap().offset;
				assert!(that.source().is_char_boundary(there));
			}
		}
	}
}

#[test]
fn an_empty_text_takes_the_whole_translation() {
	// MathML and Office Math write their root element even for nothing, so an empty text is not the translation of an empty one.
	for (print, expected) in [
		(
			Notation::MathMl,
			r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mn>1</mn><mn>2</mn></mfrac></math>"#,
		),
		(Notation::Latex, r"\frac{1}{2}"),
	] {
		let mut linked = Linked::new(Nemeth, print, Options::default());
		assert_eq!(linked.set_text(BRAILLE, &cells("?1/2#")), Change::Merged);
		assert_eq!(linked.text(PRINT), expected);
		// And an edit after that keeps it.
		linked.set_text(BRAILLE, &cells("?1/3#"));
		assert_eq!(linked.text(PRINT), expected.replace('2', "3"));
	}
	let mut linked = Linked::new(Nemeth, Notation::Omml, Options::default());
	linked.set_text(BRAILLE, &cells("x"));
	assert!(linked.text(PRINT).starts_with("<m:oMath"), "{}", linked.text(PRINT));
}

#[test]
fn a_long_text_with_its_own_spelling_throughout_can_be_edited() {
	// Every `\frac12` leaves out braces that the translation writes, and each is a place where the merge has a choice. There are thousands of them, which must not take a stack frame each.
	let mut linked = Linked::new(Nemeth, Latex, Options::default());
	linked.set_text(PRINT, &format!("{}x", r"\frac12+".repeat(6000)));
	let braille = linked.text(BRAILLE).to_string();
	let x = braille.rfind(&cells("x")).expect("the braille has an x");
	let edit = mathbridge::Edit::replace(x..x + 3, cells("y"));
	assert_eq!(linked.apply(BRAILLE, &edit), Ok(Change::Merged));
	assert!(linked.text(PRINT).starts_with(r"\frac12+\frac12+"), "the author's spelling was not kept");
	assert!(linked.text(PRINT).ends_with(r"\frac12+y"), "{}", &linked.text(PRINT)[linked.text(PRINT).len() - 20..]);
}
