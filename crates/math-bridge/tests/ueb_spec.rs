//! UEB against the published rules: ICEB's *Guidelines for Technical
//! Material* and *The Rules of Unified English Braille*, and BANA's
//! guidance. The examples are in `support/ueb_book.rs`.

#[path = "support/ueb_book.rs"]
mod ueb_book;

use math_bridge::{
	DiagnosticClass, Notation, Options,
	braille::{BrailleEncoding, ascii_to_unicode, unicode_to_ascii},
	parse, translate,
};
use ueb_book::{
	DOUBTFUL, EXAMPLES, LONE_ARROWS, OTHER_PLACEMENTS, QUOTATIONS_READ, TRAILING_SIGNS, UNSUPPORTED, WITHIN_GRADE1,
};

fn ascii_options() -> Options {
	let mut options = Options::default();
	options.ueb.output = BrailleEncoding::Ascii;
	options
}

/// The one spelling this crate gives each cell in ASCII braille.
fn canonical(ascii: &str) -> String {
	unicode_to_ascii(&ascii_to_unicode(ascii))
}

fn report(failures: Vec<String>) {
	assert!(failures.is_empty(), "{} failed:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn print_is_written_as_the_rules_write_it() {
	let options = ascii_options();
	let mut failures = Vec::new();
	for &(id, latex, braille) in EXAMPLES {
		let t = translate(latex, Notation::Latex, Notation::Ueb, &options);
		if t.text() != canonical(braille) {
			failures.push(format!("{id}: {latex} gave {}, the rules have {}", t.text(), canonical(braille)));
		}
		let all: Vec<String> = t.diagnostics().map(|d| d.to_string()).collect();
		if !all.is_empty() {
			failures.push(format!("{id}: {latex} gave diagnostics: {}", all.join("; ")));
		}
	}
	report(failures);
}

#[test]
fn braille_is_read_as_the_print_it_stands_for() {
	let options = Options::default();
	let mut failures = Vec::new();
	for &(id, latex, braille) in EXAMPLES.iter().chain(OTHER_PLACEMENTS) {
		// Braille has one dash for both lengths, unless print has both.
		let expected = parse(&latex.replace(r"\text{---}", r"\text{--}"), Notation::Latex, &options);
		for input in [braille.to_string(), ascii_to_unicode(braille)] {
			let read = parse(&input, Notation::Ueb, &options);
			if !read.tree.same_structure(&expected.tree) {
				failures.push(format!("{id}: {input} was read as {}, the print is {}", read.tree, expected.tree));
			}
			let all: Vec<String> = read.diagnostics.iter().map(|d| d.to_string()).collect();
			if !all.is_empty() {
				failures.push(format!("{id}: {input} gave diagnostics: {}", all.join("; ")));
			}
		}
	}
	report(failures);
}

#[test]
fn what_is_outside_the_subset_is_reported() {
	let options = Options::default();
	for &(id, braille, what) in UNSUPPORTED {
		let read = parse(braille, Notation::Ueb, &options);
		assert!(
			read.diagnostics.iter().any(|d| d.class() != DiagnosticClass::Malformed),
			"{id} ({what}): read as {} without a word",
			read.tree
		);
	}
}

#[test]
fn mathematics_already_in_grade1() {
	let mut options = ascii_options();
	options.ueb.grade1 = true;
	for &(id, latex, braille) in WITHIN_GRADE1 {
		let t = translate(latex, Notation::Latex, Notation::Ueb, &options);
		assert_eq!(t.text(), canonical(braille), "{id}: {latex}");
		assert!(t.is_clean(), "{id}: {latex}");
		let read = parse(braille, Notation::Ueb, &options);
		assert!(read.tree.same_structure(&t.parsed.tree), "{id}: {braille} was read as {}", read.tree);
		assert!(read.diagnostics.is_empty(), "{id}: {:?}", read.diagnostics);
	}
}

#[test]
fn signs_with_nothing_after_them() {
	let options = ascii_options();
	for &(id, latex, braille) in TRAILING_SIGNS.iter().chain(LONE_ARROWS) {
		let t = translate(latex, Notation::Latex, Notation::Ueb, &options);
		assert_eq!(t.text(), canonical(braille), "{id}");
		let read = parse(braille, Notation::Ueb, &options);
		assert!(read.tree.same_structure(&t.parsed.tree), "{id}: read as {}", read.tree);
		assert!(read.diagnostics.iter().all(|d| d.class() == DiagnosticClass::Incomplete), "{id}");
	}
}

#[test]
fn signs_with_two_readings() {
	let options = ascii_options();
	for &(id, latex, braille) in DOUBTFUL {
		let t = translate(latex, Notation::Latex, Notation::Ueb, &options);
		assert_eq!(t.text(), canonical(braille), "{id}");
		let read = parse(braille, Notation::Ueb, &options);
		assert!(read.tree.same_structure(&t.parsed.tree), "{id}: read as {}", read.tree);
		assert!(!read.diagnostics.is_empty(), "{id}");
		let ambiguous = |d: &math_bridge::Diagnostic| d.class() == DiagnosticClass::Ambiguous;
		assert!(t.diagnostics().chain(&read.diagnostics).all(ambiguous), "{id}");
	}
}

#[test]
fn quotation_marks_and_dashes_among_words() {
	for &(id, braille, tree) in QUOTATIONS_READ {
		let read = parse(braille, Notation::Ueb, &Options::default());
		assert_eq!(read.tree.to_string(), tree, "{id}: {braille}");
		let missing = |d: &math_bridge::Diagnostic| {
			matches!(d.class(), DiagnosticClass::Malformed | DiagnosticClass::Unsupported)
		};
		assert!(!read.diagnostics.iter().any(missing), "{id}: {:?}", read.diagnostics);
	}
}
