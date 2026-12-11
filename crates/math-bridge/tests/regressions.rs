//! Faults found by the property tests and by reading the code book, each
//! kept here as a fixed case.

#[path = "support/checks.rs"]
mod checks;

use Notation::{Latex, MathMl, Nemeth};
use checks::check_everything;
use math_bridge::{Affinity, DiagnosticClass, DiagnosticCode, Notation, Options, translate};

fn ascii() -> Options {
	let mut options = Options::default();
	options.nemeth.output = math_bridge::braille::BrailleEncoding::Ascii;
	options.mathml.xmlns = false;
	options
}

/// Rule 14.11.2 separates scripts that are not simultaneous with the
/// baseline indicator. It has no form for a base that is itself in a
/// script, and restating that level would be read as a deeper one. The
/// renderer has to say that the distinction was lost.
#[test]
fn a_displaced_script_above_the_baseline_is_reported() {
	let t = translate("0^{{0^0}_0}", Latex, Nemeth, &ascii());
	assert!(
		t.rendered.diagnostics.iter().any(|d| d.code == DiagnosticCode::NotRepresentable),
		"{:?}",
		t.rendered.diagnostics
	);
	// On the baseline the rule applies, and nothing is lost.
	let t = translate("{a^n}_m", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), r#"a^n";m"#);
	assert!(t.is_clean());
	let back = translate(t.text(), Nemeth, Latex, &ascii());
	assert_eq!(back.text(), "{a^n}_m");
}

/// A numeral after a left grouping sign takes no numeric indicator, so
/// dots 4-6, 2 there is both the numeral `.1` and the sign "greater than".
#[test]
fn point_one_after_a_grouping_sign() {
	let t = translate("(.1)", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), "(.1)");
	assert!(t.parsed.has(DiagnosticClass::Ambiguous));
	// Written out and read back, it is the same expression.
	let there = translate("0^{(.1)}", Latex, Nemeth, &ascii());
	assert_eq!(translate(there.text(), Nemeth, Latex, &ascii()).text(), "0^{(.1)}");

	// More digits, or the spacing of a comparison sign, settle it.
	let t = translate("(.15)", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), "(.15)");
	assert!(t.is_clean());
	let t = translate("(.1 .k x)", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), "(.1=x)");
	assert!(!t.parsed.has(DiagnosticClass::Ambiguous));
	let t = translate("(x .1 #5)", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), "(x>5)");
	assert!(t.is_clean());
}

/// A right delimiter with no partner in its own `<mrow>` may find one in
/// the row around it. It must not be reported before that is known.
#[test]
fn a_delimiter_paired_across_an_mrow() {
	let input = "<mrow><mo>(</mo><mrow><mi>x</mi><mo>)</mo></mrow></mrow>";
	let t = translate(input, MathMl, Latex, &ascii());
	assert_eq!(t.text(), "(x)");
	assert!(t.is_clean(), "{:?}", t.diagnostics().collect::<Vec<_>>());

	// With a depth limit too small to pair every delimiter, the ones left
	// over are reported, and they are still there.
	let mut shallow = ascii();
	shallow.limits.max_depth = 2;
	let input = "<mo>(</mo><mo>(</mo><mo>(</mo><mi>x</mi><mo>)</mo><mo>)</mo><mo>)</mo>";
	check_everything(input, MathMl, &shallow);
	let t = translate(input, MathMl, Latex, &shallow);
	assert_eq!(t.text(), "(((x)))");
	let codes: Vec<DiagnosticCode> = t.diagnostics().map(|d| d.code).collect();
	assert_eq!(codes, [DiagnosticCode::NestingTooDeep, DiagnosticCode::UnmatchedClose]);
}

/// An empty token element, and a right delimiter taken into a group,
/// leave no segment that names a node missing from the tree.
#[test]
fn segments_always_name_nodes_of_the_tree() {
	for input in [
		"<mi></mi>",
		"<mn/>",
		"<msup><mi></mi><mn>2</mn></msup>",
		"<mo>(</mo><mi>x</mi><mo>)</mo>",
		"<mo>(</mo><msup><mo>)</mo><mn>2</mn></msup>",
	] {
		check_everything(input, MathMl, &ascii());
	}
}

/// The tags around a token have no counterpart, but a cursor in them stays
/// with the token: here, inside the group and not before the script.
#[test]
fn a_cursor_in_markup_stays_with_its_node() {
	let input = "<msup><mn>0</mn><mrow><mo>(</mo><mn>0</mn><mo>)</mo></mrow></msup>";
	let t = translate(input, MathMl, Latex, &ascii());
	assert_eq!(t.text(), "0^{(0)}");
	let group = Span { start: 3, end: 6 };
	let from = input.find("<mo>(").unwrap();
	let to = input.find("</mrow>").unwrap();
	for offset in from + 1..=to {
		for affinity in [Affinity::Before, Affinity::After] {
			let mapped = t.to_target(offset, affinity).unwrap().offset;
			assert!((group.start..=group.end).contains(&mapped), "offset {offset} went to {mapped}");
		}
	}
}

struct Span {
	start: usize,
	end: usize,
}

/// A CDATA section holds character data. It is not read, and it must not
/// be passed over like a comment.
#[test]
fn a_cdata_section_is_reported() {
	for input in ["<mi>x</mi><![CDATA[y]]>", "<mi><![CDATA[y > z]]></mi>"] {
		check_everything(input, MathMl, &ascii());
		let t = translate(input, MathMl, Latex, &ascii());
		assert!(t.parsed.has(DiagnosticClass::Unsupported), "{input}");
	}
	// A comment, a processing instruction, and a document type declaration
	// carry no notation and are passed over.
	let t =
		translate("<?xml version=\"1.0\"?><!DOCTYPE math><!-- c --><math><mi>x</mi></math>", MathMl, Latex, &ascii());
	assert_eq!(t.text(), "x");
	assert!(t.is_clean());
}
