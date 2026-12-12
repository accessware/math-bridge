//! Nemeth output and input checked against the code book.
//!
//! The examples come from *The Nemeth Braille Code for Mathematics and
//! Science Notation 2022* (Braille Authority of North America), as amended
//! by the errata approved in October 2025. Each is cited by its number in
//! that book. Its print is transcribed by hand into LaTeX, and its braille
//! is given in the ASCII braille the book's own electronic edition uses,
//! with the book's opening and closing Nemeth Code indicators left off.
//!
//! The examples are quoted from that book, which is © 2022 The Braille
//! Authority of North America ("This material may be duplicated, but not
//! altered or sold."). They are BANA's material, quoted here to check this
//! software against the code, and are not covered by this repository's MIT
//! licence. See `docs/research.md`.
//!
//! The examples that must translate exactly, in both directions, are the
//! table in `support/code_book.rs`. The smaller tables here are examples
//! that this crate reads but deliberately reports on: notation outside its
//! subset, and braille with more than one reading.
//!
//! Only examples that fall inside this crate's subset, or on its edge,
//! are here; see `docs/coverage.md` for what the subset is and for the
//! rules each example exercises.

#[path = "support/code_book.rs"]
mod code_book;

use code_book::{DOUBTFUL_WORDS, EXAMPLES};
use math_bridge::{
	DiagnosticClass, Notation, Options,
	braille::{BrailleEncoding, ascii_to_unicode},
	parse, render, translate,
};

/// Examples that are a sign on its own. The sign must be written and read
/// as the book has it; that it has nothing on either side is reported, and
/// that is all that may be reported.
const LONE_SIGNS: &[(&str, &str, &str)] = &[
	("21-1", r"\ne", "/.k"),
	("21-3", r"\notin", "/`e"),
	("22-4", r"\to", "$o"),
	("22-6", r"\leftarrow", "$[33"),
	("22-7", r"\leftrightarrow", "$[33o"),
	("22-8", r"\uparrow", "$<33o"),
	("22-9", r"\downarrow", "$%33o"),
	("22-10", r"\updownarrow", "$<[33o"),
	("22-19", r"\Rightarrow", "$77o"),
	("22-20", r"\Leftarrow", "$[77"),
	("22-21", r"\Leftrightarrow", "$[77o"),
	("14-94", r"\int_{u=a}", "!;u ;.k a"),
	("15-71", r"\widehat{=}", r#"".k<_<]"#),
	("15-82", r"\mathring{=}", r#"".k<.*]"#),
	("15-83", r"\overset{?}{=}", r#"".k<_8]"#),
	("15-84", r"\underset{?}{=}", r#"".k%_8]"#),
];

/// Examples with a diagonal fraction line inside fraction indicators (Rule
/// 13.2.2). They are read as fractions with a horizontal line, which is
/// reported as unsupported, so they are checked in one direction only.
const DIAGONAL_FRACTIONS: &[(&str, &str, &str)] = &[
	("13-6", r"\frac{a+b}{c+d}", "?a+b_/c+d#"),
	("13-7", r"3\frac{x}{y}", "#3?x_/y#"),
	("13-9", r"2\frac{3}{4}x", "#2_?3_/4_#x"),
	("13-19", r"4\frac{3}{8}", "#4_?3_/8_#"),
	("13-21", r"x\frac{3}{8}", "x?3_/8#"),
	("13-26", r"\frac{\frac{2}{3}}{\frac{3}{2}}", ",??2_/3#,/?3_/2#,#"),
];

/// Examples with a left superscript or subscript (Rule 14.5), which this
/// crate does not support. They must be reported as such, not read as
/// something else.
const LEFT_SCRIPTS: &[(&str, &str)] = &[
	("14-23", r#"~x"n"#),
	("14-24", r#"~-"x"#),
	("14-25", r#";x"n"#),
	("14-26", r#";x"n;y"#),
	("14-122", r#";a~n"x"#),
	("14-126", r#"~a";b"x"#),
	("14-127", r#";b"~a"x"#),
];

/// Examples in which a left script follows a right script. The same cells
/// also spell a right script displaced to the right of the one before it
/// (Rule 14.11.2, Examples 14-124, 14-125, and 14-128), which is how they
/// are read. That there is another reading must be reported.
const LEFT_OR_DISPLACED_SCRIPTS: &[(&str, &str)] = &[
	("14-34", r#"p;b"~c"x"#),
	("14-35", r#"p~b";c"x"#),
	("14-103", r#"p~b"~c"q"#),
	("14-104", r#",p;b";c",q"#),
	("14-105", r#",p1";2",q"#),
	("24-7", r#"p~b"~c"x"#),
	("24-8", r#"p~b";c"x"#),
];

/// Examples of constructs outside the subset whose cells could be taken
/// for something inside it. They must be reported as unsupported and must
/// not be reported as mistakes in the braille.
const LOOKALIKES: &[(&str, &str, &str)] = &[
	("15-43", "(n%k)", "a binomial coefficient"),
	("15-44", r#"(g;j"%a;j")"#, "a binomial coefficient"),
	("19-38", "(n+k%k)", "a binomial coefficient"),
	("15-60", r#"",a,b<$[33*]"#, "an arrow with a dot for a right end, over letters"),
	("15-61", r#"",a,b<$*33*]"#, "a line with a dot at each end, over letters"),
	("15-63", r#"",a,b<$*33]"#, "a line with a dot at the left end, over letters"),
	("15-64", r#"",a,b<$*33o]"#, "an arrow with a dot for a left end, over letters"),
	("15-65", r#"",a,b<$33*]"#, "a line with a dot at the right end, over letters"),
	("8-37", "#6.5--#7.5", "a dash; two minus signs would have a dot 5 between them"),
	("24-4", "#t1e4", "a numeral with letters for digits"),
	("21-22", "$33o$[33", "two arrows, one above the other"),
	("22-1", "$<_[33o", "a boldface arrow"),
	("22-2", "$&33y", "an arrow with curved heads"),
	("22-3", "$~=77", "a spear with a blunted head"),
	("22-11", "$~33o", "a slanting arrow"),
	("22-14", "$;[33", "a slanting arrow"),
	("22-17", "$59o", "a curved arrow"),
	("22-18", "$[59", "a curved arrow"),
	("22-22", "$3o", "a short arrow"),
	("22-24", "$[3o", "a short arrow"),
	("22-25", "$333o", "a long arrow"),
	("22-26", "$[333", "a long arrow"),
	("22-27", "$[333o", "a long arrow"),
	("22-28", "$_33o", "a boldface arrow"),
	("22-31", "$33=", "an arrow with a blunted head"),
	("22-45", "$,[33,o", "an arrow with half barbs"),
	("22-50", "$[33`o", "an arrow with half a barb on the right"),
];

/// Examples whose braille has a function name with no space after it, so
/// that the letters could as well be letters side by side (Rule 18.1). They
/// must be written exactly, and read back to the same tree with nothing
/// reported but that ambiguity.
const UNSPACED_FUNCTION_NAMES: &[(&str, &str, &str)] = &[
	("18-20", r"1/\cos-\cos=\tan\cdot\sin", "#1_/cos -cos .k tan *sin"),
	("18-21", r"\frac{1}{\cos}-\cos=\tan\cdot\sin", "?1/cos#-cos .k tan *sin"),
];

/// Examples with a closing quotation mark, whose cells are also the empty
/// set.
const QUOTATION_MARKS: &[(&str, &str)] = &[("6-28", "8x .k y_0"), ("8-5", "8#4.9_0 '''"), ("8-17", "8$4+$c .k $t_0")];

fn ascii_options() -> Options {
	let mut options = Options::default();
	options.nemeth.output = BrailleEncoding::Ascii;
	options
}

/// Puts a string of the book's ASCII braille into the one spelling this
/// crate writes, by way of the cells themselves: ASCII braille has two
/// characters for some cells (`~` and `^`, `` ` `` and `@`, and the two
/// cases of every letter).
fn canonical(ascii: &str) -> String {
	math_bridge::braille::unicode_to_ascii(&ascii_to_unicode(ascii))
}

fn report(failures: Vec<String>) {
	assert!(failures.is_empty(), "{} failed:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn print_is_written_as_the_book_writes_it() {
	let options = ascii_options();
	let mut failures = Vec::new();
	for &(id, latex, braille) in EXAMPLES {
		let t = translate(latex, Notation::Latex, Notation::Nemeth, &options);
		if t.text() != canonical(braille) {
			failures.push(format!("Example {id}: {latex} gave {:?}, the book has {:?}", t.text(), canonical(braille)));
		}
		if !t.is_clean() {
			let all: Vec<String> = t.diagnostics().map(|d| d.to_string()).collect();
			failures.push(format!("Example {id}: {latex} gave diagnostics: {}", all.join("; ")));
		}
	}
	report(failures);
}

#[test]
fn braille_is_read_as_the_print_it_stands_for() {
	let options = Options::default();
	let mut failures = Vec::new();
	for &(id, latex, braille) in EXAMPLES {
		let expected = parse(latex, Notation::Latex, &options);
		for input in [braille.to_string(), ascii_to_unicode(braille)] {
			let read = parse(&input, Notation::Nemeth, &options);
			if !read.tree.same_structure(&expected.tree) {
				failures
					.push(format!("Example {id}: {input} was read as {}, the print is {}", read.tree, expected.tree));
			}
			if !read.diagnostics.is_empty() {
				let all: Vec<String> = read.diagnostics.iter().map(|d| d.to_string()).collect();
				failures.push(format!("Example {id}: {input} gave diagnostics: {}", all.join("; ")));
			}
		}
	}
	report(failures);
}

#[test]
fn braille_read_and_written_again_is_unchanged() {
	let options = ascii_options();
	let mut failures = Vec::new();
	for &(id, _, braille) in EXAMPLES {
		let t = translate(braille, Notation::Nemeth, Notation::Nemeth, &options);
		if t.text() != canonical(braille) {
			failures.push(format!("Example {id}: {:?} came back as {:?}", canonical(braille), t.text()));
		}
	}
	report(failures);
}

#[test]
fn words_that_could_be_letters_are_read_and_reported() {
	let options = ascii_options();
	for &(id, latex, braille) in DOUBTFUL_WORDS {
		let t = translate(latex, Notation::Latex, Notation::Nemeth, &options);
		assert_eq!(t.text(), canonical(braille), "Example {id}");
		assert!(!t.rendered.diagnostics.is_empty(), "Example {id}");
		assert!(t.diagnostics().all(|d| d.class() == DiagnosticClass::Ambiguous), "Example {id}");
		let read = parse(braille, Notation::Nemeth, &options);
		assert!(read.tree.same_structure(&t.parsed.tree), "Example {id}: read as {}", read.tree);
		assert!(read.diagnostics.iter().all(|d| d.class() == DiagnosticClass::Ambiguous), "Example {id}");
		assert!(read.has(DiagnosticClass::Ambiguous), "Example {id}");
	}
}

#[test]
fn lone_signs() {
	let options = ascii_options();
	for &(id, latex, braille) in LONE_SIGNS {
		let t = translate(latex, Notation::Latex, Notation::Nemeth, &options);
		assert_eq!(t.text(), canonical(braille), "Example {id}");
		assert!(t.diagnostics().all(|d| d.class() == DiagnosticClass::Incomplete), "Example {id}");
		let back = translate(braille, Notation::Nemeth, Notation::Latex, &options);
		assert!(back.parsed.tree.same_structure(&t.parsed.tree), "Example {id}: read as {}", back.parsed.tree);
	}
}

#[test]
fn diagonal_fraction_lines_are_read_and_reported() {
	let options = Options::default();
	for &(id, latex, braille) in DIAGONAL_FRACTIONS {
		let expected = parse(latex, Notation::Latex, &options);
		let read = parse(braille, Notation::Nemeth, &options);
		assert!(read.tree.same_structure(&expected.tree), "Example {id}: read as {}", read.tree);
		assert!(!read.diagnostics.is_empty(), "Example {id}: the diagonal line must be reported");
		assert!(read.diagnostics.iter().all(|d| d.class() == DiagnosticClass::Unsupported), "Example {id}");
	}
}

#[test]
fn left_scripts_are_reported_as_unsupported() {
	let options = Options::default();
	for &(id, braille) in LEFT_SCRIPTS {
		let read = parse(braille, Notation::Nemeth, &options);
		assert!(read.has(DiagnosticClass::Unsupported), "Example {id}: read as {} without a word", read.tree);
	}
}

#[test]
fn a_script_that_may_be_a_left_script_is_reported_as_ambiguous() {
	let options = Options::default();
	for &(id, braille) in LEFT_OR_DISPLACED_SCRIPTS {
		let read = parse(braille, Notation::Nemeth, &options);
		assert!(read.has(DiagnosticClass::Ambiguous), "Example {id}: read as {} without a word", read.tree);
	}
}

#[test]
fn function_names_without_a_space_are_read_and_reported() {
	let options = ascii_options();
	for &(id, latex, braille) in UNSPACED_FUNCTION_NAMES {
		let print = parse(latex, Notation::Latex, &options);
		assert!(print.diagnostics.is_empty(), "Example {id}: {:?}", print.diagnostics);
		let written = render(&print.tree, Notation::Nemeth, &options);
		assert_eq!(written.text, canonical(braille), "Example {id}");
		assert!(written.diagnostics.is_empty(), "Example {id}: {:?}", written.diagnostics);
		let read = parse(braille, Notation::Nemeth, &options);
		assert!(read.tree.same_structure(&print.tree), "Example {id}: read as {}", read.tree);
		assert!(read.has(DiagnosticClass::Ambiguous), "Example {id}");
		let other: Vec<String> = read
			.diagnostics
			.iter()
			.filter(|d| d.class() != DiagnosticClass::Ambiguous)
			.map(|d| d.to_string())
			.collect();
		assert!(other.is_empty(), "Example {id}: {}", other.join("; "));
	}
}

/// Example 23-56, `a|b`. While it is being typed it could also be the
/// beginning of a product with an absolute value, which is reported, but
/// not as anything missing.
#[test]
fn a_bar_for_an_operation() {
	let options = ascii_options();
	let print = parse(r"a\mid b", Notation::Latex, &options);
	assert!(print.diagnostics.is_empty());
	let written = render(&print.tree, Notation::Nemeth, &options);
	assert_eq!(written.text, canonical("a|b"));
	assert!(written.diagnostics.is_empty());
	let read = parse("a|b", Notation::Nemeth, &options);
	assert!(read.tree.same_structure(&print.tree), "{}", read.tree);
	assert_eq!(read.diagnostics.iter().map(|d| d.class()).collect::<Vec<_>>(), [DiagnosticClass::Ambiguous]);
}

/// Example 21-18, `x | x .k y~2`. The spaces say that the bar means "such
/// that". Print does not, outside braces, and the LaTeX says so.
#[test]
fn such_that_without_braces() {
	let options = ascii_options();
	let t = translate("x | x .k y~2", Notation::Nemeth, Notation::Latex, &options);
	assert_eq!(t.text(), r"x\mid x=y^2");
	assert!(t.parsed.diagnostics.is_empty());
	assert_eq!(t.rendered.diagnostics.iter().map(|d| d.class()).collect::<Vec<_>>(), [DiagnosticClass::Ambiguous]);
	assert_eq!(t.parsed.render(Notation::Nemeth, &options).text, canonical("x | x .k y~2"));
	assert!(parse(t.text(), Notation::Latex, &options).has(DiagnosticClass::Ambiguous));
}

#[test]
fn quotation_marks_are_not_silently_the_empty_set() {
	for &(id, braille) in QUOTATION_MARKS {
		let read = parse(braille, Notation::Nemeth, &Options::default());
		let quotation = |d: &math_bridge::Diagnostic| d.alternatives.iter().any(|a| a.contains("quotation"));
		assert!(read.diagnostics.iter().any(quotation), "Example {id}: read as {}", read.tree);
	}
}

#[test]
fn lookalikes_are_unsupported_and_not_mistakes() {
	let options = Options::default();
	for &(id, braille, what) in LOOKALIKES {
		let read = parse(braille, Notation::Nemeth, &options);
		assert!(read.has(DiagnosticClass::Unsupported), "Example {id} ({what}): read as {}", read.tree);
		let other: Vec<String> = read
			.diagnostics
			.iter()
			.filter(|d| d.class() != DiagnosticClass::Unsupported)
			.map(|d| d.to_string())
			.collect();
		assert!(other.is_empty(), "Example {id} ({what}): {}", other.join("; "));
	}
}
