//! Source mapping: which text in one notation corresponds to which text in
//! another, and where a cursor in one belongs in the other.
//!
//! Positions in these tests are counted in characters (for braille, cells)
//! so that they can be read against the strings; the helpers convert to the
//! byte offsets the API uses.

use Affinity::{After, Before};
use Notation::{AsciiMath, Latex, MathMl, Nemeth, Omml};
use math_bridge::{
	Affinity, Edit, MapKind, Notation, OffsetUnit, Options, Part, Session, Slot, Span, Translation,
	text::convert_offset, translate,
};

fn options() -> Options {
	let mut options = Options::default();
	options.mathml.xmlns = false;
	options
}

fn bytes(text: &str, chars: usize) -> usize {
	convert_offset(text, chars, OffsetUnit::Scalar, OffsetUnit::Utf8).expect("a position within the text")
}

fn chars(text: &str, bytes: usize) -> usize {
	convert_offset(text, bytes, OffsetUnit::Utf8, OffsetUnit::Scalar).expect("a character boundary")
}

/// Where the cursor at character `at` of the input belongs in the output.
fn forward(t: &Translation, at: usize, affinity: Affinity) -> (usize, MapKind) {
	let mapped = t.to_target(bytes(&t.parsed.source, at), affinity).expect("an offset within the input");
	(chars(t.text(), mapped.offset), mapped.kind)
}

/// Where the cursor at character `at` of the output belongs in the input.
fn backward(t: &Translation, at: usize, affinity: Affinity) -> (usize, MapKind) {
	let mapped = t.to_source(bytes(t.text(), at), affinity).expect("an offset within the output");
	(chars(&t.parsed.source, mapped.offset), mapped.kind)
}

/// The correspondence as text: each piece of the input with its
/// counterpart, or `-` if it has none.
fn pairs(t: &Translation) -> Vec<(String, String)> {
	t.map
		.source_segments()
		.map(|(source, target)| {
			let from = source.span.slice(&t.parsed.source).unwrap_or_default().to_string();
			let to = target.and_then(|s| s.span.slice(t.text())).unwrap_or("-").to_string();
			(from, to)
		})
		.collect()
}

fn pair(from: &str, to: &str) -> (String, String) {
	(from.to_string(), to.to_string())
}

#[test]
fn the_parts_of_a_fraction_correspond() {
	let t = translate(r"\frac{1}{2}", Latex, Nemeth, &options());
	assert_eq!(t.text(), "⠹⠂⠌⠆⠼");
	assert_eq!(
		pairs(&t),
		[
			// The command is the opening indicator.
			pair(r"\frac", "⠹"),
			// The braces around the numerator are LaTeX's own.
			pair("{", "-"),
			pair("1", "⠂"),
			pair("}", "-"),
			// The brace that begins the denominator does the work of the
			// fraction line, and the last brace that of the closing
			// indicator.
			pair("{", "⠌"),
			pair("2", "⠆"),
			pair("}", "⠼"),
		]
	);

	// What each piece is, in terms of the tree.
	let parts: Vec<Part> = t.parsed.segments.iter().map(|s| s.part).collect();
	assert_eq!(
		parts,
		[
			Part::Open,
			Part::Before(Slot::Numerator),
			Part::Char(0),
			Part::After(Slot::Numerator),
			Part::Before(Slot::Denominator),
			Part::Char(0),
			Part::Close,
		]
	);
}

#[test]
fn the_same_fraction_from_the_braille_side() {
	let t = translate("⠹⠂⠌⠆⠼", Nemeth, Latex, &options());
	assert_eq!(t.text(), r"\frac{1}{2}");
	assert_eq!(pairs(&t), [pair("⠹", r"\frac"), pair("⠂", "1"), pair("⠌", "{"), pair("⠆", "2"), pair("⠼", "}")]);

	// One position in the braille, between the opening indicator and the
	// numerator, is two positions in the LaTeX: either side of the brace
	// LaTeX needs there. Affinity chooses.
	assert_eq!(forward(&t, 1, Before), (5, MapKind::Exact));
	assert_eq!(forward(&t, 1, After), (6, MapKind::Exact));
	// And both of those lead back to the one position.
	assert_eq!(backward(&t, 5, Before).0, 1);
	assert_eq!(backward(&t, 6, After).0, 1);
	// A cursor attached to the generated brace itself is still placed.
	assert_eq!(backward(&t, 6, Before), (1, MapKind::Snapped));
}

#[test]
fn an_indicator_has_no_counterpart() {
	// The baseline indicator after a superscript exists only in braille.
	let t = translate("x^2+1", Latex, Nemeth, &options());
	assert_eq!(t.text(), "⠭⠘⠆⠐⠬⠂");
	assert_eq!(pairs(&t), [pair("x", "⠭"), pair("^", "⠘"), pair("2", "⠆"), pair("+", "⠬"), pair("1", "⠂")]);
	let unmatched: Vec<&str> = t
		.map
		.target_segments()
		.filter(|(_, source)| source.is_none())
		.filter_map(|(segment, _)| segment.span.slice(t.text()))
		.collect();
	assert_eq!(unmatched, ["⠐"]);

	// After the `2`: still in the superscript, or back on the baseline.
	assert_eq!(forward(&t, 3, Before), (3, MapKind::Exact));
	assert_eq!(forward(&t, 3, After), (4, MapKind::Exact));
	// Both sides of the indicator are the same place in the LaTeX.
	assert_eq!(backward(&t, 3, Before), (3, MapKind::Exact));
	assert_eq!(backward(&t, 4, After), (3, MapKind::Exact));

	// The numeric indicator is likewise braille's own.
	let t = translate("12+3", Latex, Nemeth, &options());
	assert_eq!(t.text(), "⠼⠂⠆⠬⠒");
	assert_eq!(forward(&t, 0, After), (1, MapKind::Exact));
	assert_eq!(backward(&t, 0, After), (0, MapKind::Snapped));
	assert_eq!(backward(&t, 1, Before), (0, MapKind::Snapped));
}

#[test]
fn numerals_map_digit_by_digit() {
	let t = translate("3.14", Latex, Nemeth, &options());
	assert_eq!(t.text(), "⠼⠒⠨⠂⠲");
	assert_eq!(pairs(&t), [pair("3", "⠒"), pair(".", "⠨"), pair("1", "⠂"), pair("4", "⠲")]);
	for at in 1..=4 {
		assert_eq!(forward(&t, at, Before), (at + 1, MapKind::Exact));
		assert_eq!(backward(&t, at + 1, Before), (at, MapKind::Exact));
	}
}

#[test]
fn a_symbol_of_several_characters_is_one_piece() {
	let t = translate(r"\alpha+1", Latex, Nemeth, &options());
	assert_eq!(t.text(), "⠨⠁⠬⠂");
	assert_eq!(pairs(&t), [pair(r"\alpha", "⠨⠁"), pair("+", "⠬"), pair("1", "⠂")]);
	// A cursor inside `\alpha` goes to the nearer end of the letter.
	assert_eq!(forward(&t, 2, Before), (0, MapKind::Interior));
	assert_eq!(forward(&t, 4, Before), (2, MapKind::Interior));
	// And one inside the two-cell letter to the nearer end of `\alpha`.
	assert_eq!(backward(&t, 1, Before), (6, MapKind::Interior));
}

#[test]
fn order_may_differ_between_notations() {
	// LaTeX allows the superscript first. Nemeth writes the subscript
	// first (Rule 14.11.1), and a numeric one with no indicator (Rule 14.6).
	let t = translate("x^2_1", Latex, Nemeth, &options());
	assert_eq!(t.text(), "⠭⠂⠘⠆");
	assert_eq!(pairs(&t), [pair("x", "⠭"), pair("^", "⠘"), pair("2", "⠆"), pair("_", "-"), pair("1", "⠂")]);

	// The text `^2`, and the text `_1`, wherever they went.
	let source = &t.parsed.source;
	let span = |from: usize, to: usize| Span::new(bytes(source, from), bytes(source, to));
	let cells = |spans: Vec<Span>| -> Vec<(usize, usize)> {
		spans.into_iter().map(|s| (chars(t.text(), s.start), chars(t.text(), s.end))).collect()
	};
	assert_eq!(cells(t.map.target_spans(span(1, 3))), [(2, 4)]);
	assert_eq!(cells(t.map.target_spans(span(3, 5))), [(1, 2)]);
	// A selection across both is two stretches of the braille joined up.
	assert_eq!(cells(t.map.target_spans(span(0, 5))), [(0, 4)]);

	// After the `_` is the start of the subscript, though the mark itself
	// has no counterpart.
	assert_eq!(forward(&t, 4, Before), (1, MapKind::Snapped));
	assert_eq!(forward(&t, 4, After), (1, MapKind::Exact));
	// The end of the LaTeX is the end of the subscript, which in the
	// braille is in the middle.
	assert_eq!(forward(&t, 5, Before), (2, MapKind::Exact));
}

#[test]
fn an_unfinished_fraction() {
	// Typed so far: opening indicator, numerator, fraction line.
	let t = translate("⠹⠂⠌", Nemeth, Latex, &options());
	assert_eq!(t.text(), r"\frac{1}{}");
	assert_eq!(pairs(&t), [pair("⠹", r"\frac"), pair("⠂", "1"), pair("⠌", "{")]);
	// The end of the braille is inside the empty denominator, before the
	// brace that LaTeX was given so that it balances.
	assert_eq!(forward(&t, 3, Before), (9, MapKind::Exact));
	assert_eq!(forward(&t, 3, After), (9, MapKind::Exact));
	// That brace corresponds to nothing typed, and a cursor after it is
	// placed at the end of what was.
	assert_eq!(backward(&t, 10, Before), (3, MapKind::Snapped));

	// The other way round, with LaTeX being typed.
	let t = translate(r"\frac{1}{", Latex, Nemeth, &options());
	assert_eq!(t.text(), "⠹⠂⠌");
	assert_eq!(forward(&t, 9, Before), (3, MapKind::Exact));
	assert_eq!(backward(&t, 3, Before), (9, MapKind::Exact));
}

/// In AsciiMath the brackets around the parts of a fraction are its own,
/// and the line is between the parts and not before them.
#[test]
fn a_fraction_in_a_line() {
	let t = translate("(a+b)/c", AsciiMath, Nemeth, &options());
	assert_eq!(t.text(), "⠹⠁⠬⠃⠌⠉⠼");
	assert_eq!(
		pairs(&t),
		[
			pair("(", "⠹"),
			pair("a", "⠁"),
			pair("+", "⠬"),
			pair("b", "⠃"),
			pair(")", "-"),
			pair("/", "⠌"),
			pair("c", "⠉")
		]
	);
	// After the bracket: still over the line in braille.
	assert_eq!(forward(&t, 5, After).0, 4);
	// After the line, on both sides.
	assert_eq!(forward(&t, 6, Before).0, 5);
	assert_eq!(backward(&t, 5, After).0, 6);

	// With nothing under the line yet, the cursor goes where it will be.
	let t = translate("x/", AsciiMath, Latex, &options());
	assert_eq!(t.text(), r"\frac{x}{}");
	assert_eq!(forward(&t, 2, Before).0, 9);
}

#[test]
fn text_that_was_not_understood() {
	// An unknown command is left out of the braille (and reported). A
	// cursor in it goes to the nearest text that did carry over.
	let t = translate(r"\foo+1", Latex, Nemeth, &options());
	assert_eq!(t.text(), "⠬⠂");
	assert_eq!(pairs(&t), [pair(r"\foo", "-"), pair("+", "⠬"), pair("1", "⠂")]);
	assert_eq!(forward(&t, 2, Before), (0, MapKind::Snapped));
	assert_eq!(forward(&t, 6, Before), (2, MapKind::Exact));

	// When nothing at all carries over, the answer says so.
	let t = translate(r"\foo", Latex, Nemeth, &options());
	assert_eq!(t.text(), "");
	assert_eq!(forward(&t, 2, Before), (0, MapKind::Unmapped));

	// In MathML the default position is inside the `<math>` element.
	let t = translate("⠼", Nemeth, MathMl, &options());
	assert_eq!(t.text(), "<math></math>");
	assert_eq!(forward(&t, 1, Before), (6, MapKind::Unmapped));
}

#[test]
fn markup_around_a_token_belongs_to_the_token() {
	let t = translate("<mi>x</mi><mo>+</mo><mn>12</mn>", MathMl, Nemeth, &options());
	assert_eq!(t.text(), "⠭⠬⠂⠆");
	// Anywhere in `<mi>` is before the x; anywhere in `</mi>` is after it.
	for at in 0..=4 {
		assert_eq!(forward(&t, at, Before).0, 0, "position {at}");
	}
	for at in 5..=10 {
		assert_eq!(forward(&t, at, Before).0, 1, "position {at}");
	}
	// From the braille, a cursor lands next to the character, inside the
	// element, never between two elements' tags.
	assert_eq!(backward(&t, 0, After), (4, MapKind::Exact));
	assert_eq!(backward(&t, 1, Before), (5, MapKind::Exact));
	assert_eq!(backward(&t, 1, After), (14, MapKind::Exact));
	assert_eq!(backward(&t, 4, Before), (26, MapKind::Exact));
}

#[test]
fn every_position_maps_to_a_character_boundary() {
	let options = options();
	let cases = [
		(Latex, r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}"),
		(Latex, r"\frac{1}{\sqrt[3]{x_1^{2"),
		(Nemeth, "⠭⠀⠨⠅⠀⠹⠤⠃⠬⠤⠜⠃⠘⠆⠐⠤⠲⠁⠉⠻⠌⠆⠁⠼"),
		(Nemeth, "⠹⠂⠌⠜⠭"),
		(MathMl, "<math><mfrac><mi>α</mi><msqrt><mn>2</mn></msqrt></mfrac></math>"),
		(MathMl, "<msup><mi>x</mi><mrow><mo>(</mo><mn>1</mn>"),
	];
	for (from, input) in cases {
		for to in [Latex, Nemeth, MathMl] {
			let t = translate(input, from, to, &options);
			for (offset, _) in input.char_indices().chain([(input.len(), ' ')]) {
				for affinity in [Before, After] {
					let mapped = t.to_target(offset, affinity).unwrap();
					assert!(t.text().is_char_boundary(mapped.offset), "{from} to {to}: {input} at {offset}");
				}
			}
			for (offset, _) in t.text().char_indices().chain([(t.text().len(), ' ')]) {
				for affinity in [Before, After] {
					let mapped = t.to_source(offset, affinity).unwrap();
					assert!(input.is_char_boundary(mapped.offset), "{to} back to {from}: {input} at {offset}");
				}
			}
			// Past the end is an error. An offset inside a character is
			// treated like one inside a symbol, and still gives a boundary.
			assert!(t.to_target(input.len() + 1, Before).is_err());
			if let Some((offset, c)) = input.char_indices().find(|(_, c)| c.len_utf8() > 1) {
				let mapped = t.to_target(offset + 1, Before).unwrap();
				assert!(t.text().is_char_boundary(mapped.offset), "inside {c:?}");
				assert_ne!(mapped.kind, MapKind::Exact, "inside {c:?}");
			}
		}
	}
}

#[test]
fn offsets_in_other_units() {
	// Braille patterns are three bytes in UTF-8 and one unit in UTF-16.
	let braille = "⠹⠂⠌⠆⠼";
	assert_eq!(convert_offset(braille, 2, OffsetUnit::Scalar, OffsetUnit::Utf8), Some(6));
	assert_eq!(convert_offset(braille, 6, OffsetUnit::Utf8, OffsetUnit::Utf16), Some(2));
	assert_eq!(convert_offset(braille, 5, OffsetUnit::Utf16, OffsetUnit::Utf8), Some(15));
	// Inside a character, and past the end, there is no answer.
	assert_eq!(convert_offset(braille, 4, OffsetUnit::Utf8, OffsetUnit::Scalar), None);
	assert_eq!(convert_offset(braille, 6, OffsetUnit::Scalar, OffsetUnit::Utf8), None);

	// A character outside the Basic Multilingual Plane is two UTF-16
	// units, and a position between them is not a position.
	let text = "<mi>𝑥</mi>";
	assert_eq!(convert_offset(text, 5, OffsetUnit::Scalar, OffsetUnit::Utf16), Some(6));
	assert_eq!(convert_offset(text, 5, OffsetUnit::Utf16, OffsetUnit::Utf8), None);
	assert_eq!(convert_offset(text, 6, OffsetUnit::Utf16, OffsetUnit::Utf8), Some(8));
}

#[test]
fn a_cursor_followed_through_edits() {
	// Type a fraction in braille one cell at a time, with the cursor at
	// the end, and watch where it is in the LaTeX.
	let mut session = Session::new(Nemeth, options());
	let mut seen = Vec::new();
	for cell in ["⠹", "⠂", "⠌", "⠆", "⠼"] {
		let end = session.text().len();
		session.insert(end, cell).unwrap();
		let t = session.translate(Latex);
		let cursor = t.to_target(session.text().len(), Before).unwrap();
		seen.push((t.text().to_string(), cursor.offset));
	}
	assert_eq!(
		seen,
		[
			(r"\frac{}{}".to_string(), 5),
			(r"\frac{1}{}".to_string(), 7),
			(r"\frac{1}{}".to_string(), 9),
			(r"\frac{1}{2}".to_string(), 10),
			(r"\frac{1}{2}".to_string(), 11),
		]
	);

	// Delete the numerator. A cursor that was after it moves back with the
	// text; one before it stays.
	let edit = Edit::delete(Span::new(3, 6));
	assert_eq!(edit.transform_offset(6, Before), 3);
	assert_eq!(edit.transform_offset(9, Before), 6);
	assert_eq!(edit.transform_offset(0, Before), 0);
	session.apply(&edit).unwrap();
	assert_eq!(session.text(), "⠹⠌⠆⠼");
	assert_eq!(session.translate(Latex).text(), r"\frac{}{2}");

	// An edit that does not fall on character boundaries is refused, and
	// nothing changes.
	assert!(session.insert(1, "⠂").is_err());
	assert_eq!(session.text(), "⠹⠌⠆⠼");
}

/// In Office Math nearly all of the text is markup, which the cursor has to
/// pass over.
#[test]
fn a_cursor_in_office_math() {
	let mut options = options();
	options.omml.xmlns = false;
	let t = translate(r"\frac{a}{b}", Latex, Omml, &options);
	for (at, letter) in [(6, "a"), (9, "b")] {
		let letter = format!("<m:t>{letter}");
		let start = chars(t.text(), t.text().find(&letter).expect("the letter is there")) + "<m:t>".len();
		assert_eq!(forward(&t, at, After).0, start, "{letter}");
		assert_eq!(backward(&t, start, After).0, at, "{letter}");
		assert_eq!(forward(&t, at + 1, Before).0, start + 1, "{letter}");
	}
	// A numeral that Word has divided into two runs is one numeral.
	let omml = "<m:oMath><m:r><m:t>1</m:t></m:r><m:r><m:t>2</m:t></m:r></m:oMath>";
	let t = translate(omml, Omml, Nemeth, &options);
	assert_eq!(t.text(), "⠼⠂⠆");
	assert_eq!(forward(&t, omml.find('2').expect("a digit"), After).0, 2);
}
