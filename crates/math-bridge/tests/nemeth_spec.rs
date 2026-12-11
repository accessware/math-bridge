//! Nemeth output and input checked against the code book.
//!
//! Every row below is an example from *The Nemeth Braille Code for
//! Mathematics and Science Notation 2022* (Braille Authority of North
//! America), as amended by the errata approved in October 2025. The first
//! column is the example's number in that book, which is how to find it.
//! The second is the example's print, transcribed by hand into LaTeX. The
//! third is the example's braille in the ASCII braille the book's own
//! electronic edition uses, with the book's opening and closing Nemeth
//! Code indicators left off.
//!
//! Only examples that fall inside this crate's subset are here; see
//! `docs/coverage.md` for what the subset is and for the rules each
//! example exercises.

use math_bridge::{
	DiagnosticClass, Notation, Options,
	braille::{BrailleEncoding, ascii_to_unicode},
	parse, translate,
};

/// Examples that must translate exactly in both directions and without any
/// diagnostic.
const EXAMPLES: &[(&str, &str, &str)] = &[
	// Rule 3: the numeric indicator and the decimal point.
	("3-5", ".35", "#.35"),
	("3-6", "3.14", "#3.14"),
	("3-11", "-1", "-#1"),
	("3-12", "-.3", "-#.3"),
	("3-14", "1+x+y=0", "#1+x+y .k #0"),
	("3-24", "(x=0)", "(x .k #0)"),
	("3-25", "0=x", "#0 .k x"),
	("3-31", "(0=x)", "(0 .k x)"),
	("3-46", "(3.5)-(4.5)", "(3.5)-(4.5)"),
	("3-49", "+3", "+3"),
	("3-50", "x^2", "x^2"),
	("3-51", r"\frac{3}{x}", "?3/x#"),
	("3-52", "r5", r#"r"5"#),
	("3-53", "x-5", "x-5"),
	("3-54", r"2\times 4", "#2@*4"),
	// Rule 4: a fraction inside parentheses.
	("4-30", r"(\frac{1}{2})", "(?1/2#)"),
	// Rules 5 and 6: capital and Greek letters.
	("5-2", r"\Gamma", ".,g"),
	("6-1, first", r"\alpha", ".a"),
	("6-1, second", r"\Sigma", ".,s"),
	("6-1, third", r"\pi", ".p"),
	("6-6", r"\alpha\beta", ".a.b"),
	("6-31", "a=b", "a .k b"),
	// Rule 13: fractions.
	("13-1", r"\frac{1}{3}", "?1/3#"),
	("13-2", r"x^{\frac{1}{2}}", "x^?1/2#"),
	("13-3", r"\frac{a+b}{c}", "?a+b/c#"),
	("13-4", r"\frac{x^{\frac{1}{2}}}{2}", r#"?x^?1/2#"/2#"#),
	("13-8", r"4\frac{3}{8}", "#4_?3/8_#"),
	("13-10", "1/3", "#1_/3"),
	("13-11", "x^{1/2}", "x~1_/2"),
	("13-12", r"x^{\frac{1}{2}}/2", r#"x~?1/2#"_/2"#),
	("13-13", "x^{1/2}/7", r#"x~1_/2"_/7"#),
	("13-14", "a+b/c+d", "a+b_/c+d"),
	("13-15", "(a+b)/(c+d)", "(a+b)_/(c+d)"),
	("13-18", r"4\frac{3}{8}", "#4_?3/8_#"),
	("13-20", r"x\frac{3}{8}", "x?3/8#"),
	("13-22", r"3\frac{1}{y}", "#3?1/y#"),
	("13-23", r"\frac{\frac{3}{8}}{5}", ",??3/8#,/5,#"),
	("13-24", r"\frac{\frac{1}{2}}{2\frac{2}{3}}", ",??1/2#,/2_?2/3_#,#"),
	("13-25", r"\frac{2/3}{3/2}", ",?2_/3,/3_/2,#"),
	("13-27", r"\frac{5}{4\frac{3}{8}}", ",?5,/4_?3/8_#,#"),
	("13-31", r"\frac{a}{b^{\frac{\frac{3}{4}}{\frac{5}{6}}}}", r##"?a/b~,??3/4#,/?5/6#,#"#"##),
	// Rule 14: superscripts and subscripts.
	("14-3", "x^2", "x~2"),
	("14-4", "y^3", "y~3"),
	("14-6", "x^{-2}", "x~-2"),
	("14-7", "x_a", "x;a"),
	("14-8", "x_{-2}", "x;-2"),
	("14-9", "n^{x^y}", "n~x~~y"),
	("14-10", "x^{n_a}", "x~n~;a"),
	("14-11", "x_{n^a}", "x;n;~a"),
	("14-12", "n_{x_y}", "n;x;;y"),
	("14-13", "n^{x^{y^z}}", "n~x~~y~~~z"),
	("14-14", "x^{y^{z_a}}", "x~y~~z~~;a"),
	("14-15", "x^{y_{a^n}}", "x~y~;a~;~n"),
	("14-16", "n^{x_{a_j}}", "n~x~;a~;;j"),
	("14-17", "x_{a^{r^n}}", "x;a;~r;~~n"),
	("14-18", "x_{a^{n_b}}", "x;a;~n;~;b"),
	("14-19", "x_{p_{a^m}}", "x;p;;a;;~m"),
	("14-20", "n_{x_{y_z}}", "n;x;;y;;;z"),
	("14-36", "x_1", "x1"),
	("14-37", "x_{11}", "x11"),
	("14-40", "x_{i_1}", "x;I;;1"),
	("14-42", "12_7", "#12;7"),
	("14-43", "(CO_3)_2", "(,c,o3);2"),
	("14-44", "Na_2CO_3", ",na2,c,o3"),
	("14-46", "x_{2^n}", "x;2;~n"),
	("14-48", "x_{2+k}", "x;2+k"),
	("14-49", "x_{1/2}", "X;1_/2"),
	("14-53", "x_{1.2}", "X1.2"),
	("14-54", "x_{.6}", "X.6"),
	("14-55", r"\Sigma_0^na_k", r#".,S0~N"A;K"#),
	("14-64", "x^2+1", r#"x~2"+1"#),
	("14-65", "x_a+y^2", r#"x;a"+y~2"#),
	("14-66", r"\frac{e^{x^2}}{2}", r#"?e~x~~2"/2#"#),
	("14-91", "w^2+x^2+y^2+z^{12}=z^{12}+y^2+x^2+w^2", r#"w~2"+x~2"+y~2"+z~12 .k z~12"+y~2"+x~2"+w~2"#),
	("14-92", "2^x<3^x", r#"#2~x "k #3~x"#),
	("14-95", r"\sqrt{x^2+y^2}", r#">x~2"+y~2"]"#),
	("14-96", r"e^{\sqrt{x^2+y^2}}", "e~>x~~2~+y~~2~]"),
	("14-97", r"\frac{1}{x^2}", r##"?1/x~2"#"##),
	("14-98", r"\frac{d(\frac{x}{y})}{1+(\frac{x}{y})^2}", r#",?d(?x/y#),/1+(?x/y#)~2",#"#),
	("14-101", "(x^2+y^2)", r#"(x~2"+y~2")"#),
	("14-102", "x^{(m^n)}", "x~(m~~n~)"),
	("14-116", "(x_1+1)", "(x1+1)"),
	("14-117", "(x_1y_1+x_2y_2)", "(x1y1+x2y2)"),
	("14-121", "x_a^n", "x;a~n"),
	("14-123", "x_1^2", "x1~2"),
	("14-124", "{a^n}_m", r#"a~n";m"#),
	("14-125", "{a_m}^n", r#"a;m"~n"#),
	("14-128", "{x_1}^2", r#"x1"~2"#),
	// Rule 16: radicals.
	("16-1", r"\sqrt{2}", ">2]"),
	("16-2", r"\sqrt{x+y}", ">x+y]"),
	("16-3", r"\sqrt{x^2+1}", r#">x^2"+1]"#),
	("16-4", r"\sqrt{x^2+y^2}", r#">x^2"+y^2"]"#),
	("16-5", r"\sqrt{\frac{x}{y}}", ">?x/y#]"),
	("16-6", r"3\sqrt{a}", "#3>a]"),
	("16-7", r"\sqrt{x}^3", ">x]^3"),
	("16-10", r"\sqrt[3]{2}", "<3>2]"),
	("16-11", r"3\sqrt[3]{x+y}", "#3<3>x+y]"),
	("16-12", r"\sqrt[n]{a}", "<n>a]"),
	("16-13", r"\sqrt[m+n]{p+q}", "<m+n>p+q]"),
	("16-14", r"\sqrt{x+\sqrt{x+y}+z}", ">x+.>x+y.]+z]"),
	("16-15", r"\sqrt[3]{x^2+\sqrt[3]{x^2+y^2}+y^2}", r#"<3>x^2"+.<3>x^2"+y^2".]+y^2"]"#),
	("16-16", r"\sqrt{\sqrt[3]{x}}=\sqrt[3]{\sqrt{x}}", ">.<3>x.]] .k <3>.>x.]]"),
	("16-17", r"\sqrt{x+\sqrt{y+\sqrt{z}}}", ">x+.>y+..>z..].]]"),
	// Rule 19: signs of grouping.
	("19-9", "(x^2+y^2)(x-y)", r#"(x~2"+y~2")(x-y)"#),
	("19-10", r"4-3[4-2(6-3)]\div 3", "#4-3`(4-2(6-3)`)./3"),
	("19-36", r"(\frac{x+y}{u+v})^2", "(?x+y/u+v#)^2"),
	("19-37", r"a=[\frac{b}{c+\frac{d}{e}}]", "a .k `(,?b,/c+?d/e#,#`)"),
	("19-39", r"\sqrt{\sqrt{x}}", ">.>x.}}"),
	// Rule 20: signs of operation.
	("20-1", "x=-y", "x .k -y"),
	("20-10", r"12\div 3", "#12./3"),
	("20-36", "+2-+3", r#"+2-"+3"#),
	("20-37", "+4--1", r#"+4-"-1"#),
	("20-38", "-3+-5", r#"-#3+"-5"#),
	("20-39", r"x\mp y", "x-+y"),
	("20-40", r"x\pm y", "x+-y"),
	("20-41", r"3\times 10", "#3`*10"),
	("20-42", r"x\cdot y", "x*y"),
	// Rule 21: signs of comparison.
	("21-26", "x=y", "x .k y"),
	("21-29", "x>y", "x .1 y"),
	// Rule 24: the multipurpose indicator.
	("24-1", "x5", r#"X"5"#),
	("24-2", "x.6", r#"X".6"#),
	("24-3", r"\Sigma 2", r#".,s"2"#),
	("24-5", "c_0 10^2+c_1 10+c_2", r#"C0"10^2"+c1"10+c2"#),
	("24-6", "2n_1 5^{-3/2}-n_2 5^{-1/2}", r#"#2n1"5^-3_/2"-n2"5^-1_/2"#),
	("24-10", r"\frac{4}{-2}", "?4/-2#"),
	("24-11, the mathematics", "D2<=5", r#",d"2 "k".k #5"#),
	("24-15", "3.+.4=3.4", r#"#3."+.4 .k #3.4"#),
	("24-16", "(3.)", r#"(3.")"#),
	("24-17", r"\frac{1.}{2.}", r##"?1."/2."#"##),
];

/// Examples that are a sign on its own. The sign must be written and read
/// as the book has it; that it has nothing on either side is reported, and
/// that is all that may be reported.
const LONE_SIGNS: &[(&str, &str, &str)] = &[("21-1", r"\ne", "/.k")];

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
	("14-99", r#""x~2"<:]"#, "a bar over an expression; the directly-over indicator is the index-of-radical cell"),
	("15-79", r#""x<**]"#, "dots over a letter"),
	("19-17", r#""x+y<.(]"#, "a brace over an expression"),
	("8-37", "#6.5--#7.5", "a dash; two minus signs would have a dot 5 between them"),
	("24-4", "#t1e4", "a numeral with letters for digits"),
];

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
