//! UEB against the published rules: ICEB's *Guidelines for Technical Material* and *The Rules of Unified English Braille*, and BANA's guidance. The examples are in `support/ueb_book.rs`.

#[path = "support/ueb_book.rs"]
mod ueb_book;

use mathbridge::{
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
		let ambiguous = |d: &mathbridge::Diagnostic| d.class() == DiagnosticClass::Ambiguous;
		assert!(t.diagnostics().chain(&read.diagnostics).all(ambiguous), "{id}");
	}
}

#[test]
fn quotation_marks_and_dashes_among_words() {
	for &(id, braille, tree) in QUOTATIONS_READ {
		let read = parse(braille, Notation::Ueb, &Options::default());
		assert_eq!(read.tree.to_string(), tree, "{id}: {braille}");
		let missing =
			|d: &mathbridge::Diagnostic| matches!(d.class(), DiagnosticClass::Malformed | DiagnosticClass::Unsupported);
		assert!(!read.diagnostics.iter().any(missing), "{id}: {:?}", read.diagnostics);
	}
}

/// RUEB 9.2: typeform symbol indicators. UEB has its own for bold and script; for double-struck and sans-serif type it has only the ones a transcriber defines (RUEB 9.5.1), and RUEB 9.2.1 writes a Fraktur `ℜ` ("the set of real numbers") with the script one.
#[test]
fn typefaces() {
	let options = ascii_options();
	for (latex, braille) in [
		(r"x\in\mathbb{R}", ";x ^e @#2;,r"),
		(r"\mathcal{L}", "@2;,l"),
		(r"\mathsf{h}", "^#2;h"),
		(r"\boldsymbol{\alpha}\boldsymbol{\beta}", "^2.a^2.b"),
		(r"\mathbf{A}\mathbf{B}", "^2,a^2,b"),
		(r"\mathbf{x}_1", "^2x;5#a"),
		(r"2\mathbf{v}", "#b^2v"),
		(r"\hat{\mathbf{v}}", r#"^2v;":"#),
		(r"\|\mathbf{v}\|", r"_\_\^2v_\_\"),
		(r"\mathbf{v}\cdot\mathbf{w}", r#"^2v"4^2w"#),
	] {
		let t = translate(latex, Notation::Latex, Notation::Ueb, &options);
		assert_eq!(t.text(), braille, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
		let back = translate(braille, Notation::Ueb, Notation::Latex, &options);
		assert_eq!(back.text(), latex, "{braille}");
		assert!(back.is_clean(), "{braille}: {:?}", back.diagnostics().collect::<Vec<_>>());
	}
	// RUEB 9.2.1.
	let t = translate(r"\mathfrak{R}", Notation::Latex, Notation::Ueb, &options);
	assert_eq!(t.text(), "@2;,r");
	assert!(t.diagnostics().all(|d| d.class() == DiagnosticClass::Ambiguous) && !t.is_clean());
	assert_eq!(translate("@2;,r", Notation::Ueb, Notation::Latex, &options).text(), r"\mathcal{R}");
	// Standing alone, a bold v is still the word "very".
	let read = parse("^2v", Notation::Ueb, &options);
	assert!(read.has(DiagnosticClass::Malformed));
	// As it is typed.
	for braille in ["^2", "^2;", "@#2;,", ";x ^e @#2"] {
		let read = parse(braille, Notation::Ueb, &options);
		assert!(read.has(DiagnosticClass::Incomplete), "{braille:?}: {:?}", read.diagnostics);
		assert!(!read.has(DiagnosticClass::Malformed), "{braille:?}: {:?}", read.diagnostics);
	}
	// Before a digit it goes before the numeric indicator (GTM 2.7).
	let read = parse("^2#a", Notation::Ueb, &options);
	assert!(read.diagnostics.is_empty(), "{:?}", read.diagnostics);
	assert_eq!(read.tree.to_string(), r#"(row (num "𝟏"))"#);
	// It sets only the first digit of a longer numeral, which the tree has no form for, and that is reported.
	let read = parse("^2#ab", Notation::Ueb, &options);
	assert!(read.has(DiagnosticClass::Unsupported));
	// Before anything else it is passed over, and that is reported.
	let read = parse("^2\"6", Notation::Ueb, &options);
	assert!(read.has(DiagnosticClass::Unsupported));
}

/// The signs in a circle, put together as GTM 14.3.1 puts the circled plus, and the closed integral of GTM 11.1.
#[test]
fn function_names_are_written_in_full() {
	// The 2025 revision of GTM 1.7 says that function names are not words, and writes `sin` in full where GTM 9 (2014) contracts it. Both are read.
	let options = ascii_options();
	for (latex, braille, contracted) in [
		(r"\sin\theta", "sin.?", "s9.?"),
		(r"x\sin 60", ";x sin#fj", ";x s9#fj"),
		(r"\sinh x", "sinh ;x", "s9h ;x"),
		(r"\cosh x", "cosh ;x", "co% ;x"),
		(r"\arctan x", "arctan ;x", ">ctan ;x"),
		(r"\arg z", "arg ;z", ">g ;z"),
	] {
		let t = translate(latex, Notation::Latex, Notation::Ueb, &options);
		assert_eq!(t.text(), braille, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
		let print = parse(latex, Notation::Latex, &options);
		for input in [braille, contracted] {
			let read = parse(input, Notation::Ueb, &options);
			assert!(read.tree.same_structure(&print.tree), "{input} was read as {}", read.tree);
			assert!(read.diagnostics.is_empty(), "{input}: {:?}", read.diagnostics);
		}
	}
}

#[test]
fn signs_in_a_circle_and_the_closed_integral() {
	let options = ascii_options();
	for (latex, braille) in [
		(r"x\oplus y", r#"x;$=["6:y"#),
		(r"a\ominus b", r#"a;$=["-:b"#),
		(r"a\otimes b", r#"a;$=["8:b"#),
		(r"a\odot b", r#"a;$=["4:b"#),
		(r"\oint x", "@!x"),
		(r"\oint_Cf", "@!;5,cf"),
		(r"\oint_S\vec{E}\cdot d\vec{A}=\frac{Q_{enc}}{\epsilon_0}", r#";;@!5,s,e^:"4d,a^: "7 ;;(,q5<enc>./.e5#j)"#),
	] {
		let t = translate(latex, Notation::Latex, Notation::Ueb, &options);
		assert_eq!(t.text(), braille, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
		let back = translate(braille, Notation::Ueb, Notation::Latex, &options);
		assert_eq!(back.text(), latex, "{braille}");
		assert!(back.is_clean(), "{braille}: {:?}", back.diagnostics().collect::<Vec<_>>());
	}
	// With nothing but a space after it, it takes no terminator (GTM 14.1.2).
	let read = parse(r#"#b ;$=["6 #c"#, Notation::Ueb, &options);
	assert!(read.diagnostics.is_empty(), "{:?}", read.diagnostics);
	// Before anything else, it does.
	let read = parse(r#"#b$=["6#c"#, Notation::Ueb, &options);
	assert!(read.has(DiagnosticClass::Malformed), "{:?}", read.diagnostics);
}
