//! Examples from the code book that this crate must reproduce exactly.
//!
//! Every row is an example from *The Nemeth Braille Code for Mathematics
//! and Science Notation 2022* (Braille Authority of North America), as
//! amended by the errata approved in October 2025. The first column is the
//! example's number in that book, which is how to find it. The second is
//! the example's print, transcribed by hand into LaTeX. The third is the
//! example's braille in the ASCII braille the book's own electronic edition
//! uses, with the book's opening and closing Nemeth Code indicators left
//! off.
//!
//! The examples are quoted from that book, which is © 2022 The Braille
//! Authority of North America ("This material may be duplicated, but not
//! altered or sold."). They are BANA's material, quoted here to check this
//! software against the code, and are not covered by this repository's MIT
//! licence. See `docs/research.md`.
//!
//! Examples 24-9 and 24-10 are not here: the errata delete Rule 24.1.e and
//! the examples that went with it.
//!
//! The table is in a file of its own so that the comparison tool in
//! `tools/mathcat-diff` can read the same rows.

/// Examples that must translate exactly in both directions and without any
/// diagnostic.
pub const EXAMPLES: &[(&str, &str, &str)] = &[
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
	("24-11, the mathematics", "D2<=5", r#",d"2 "k".k #5"#),
	("24-15", "3.+.4=3.4", r#"#3."+.4 .k #3.4"#),
	("24-16", "(3.)", r#"(3.")"#),
	("24-17", r"\frac{1.}{2.}", r##"?1."/2."#"##),
];
