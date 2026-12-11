//! Stateless translation: complete expressions, then unfinished and faulty
//! ones, with what the library reports about each.
//!
//! ```text
//! cargo run -p math-bridge --example translate
//! ```

use math_bridge::{Notation, Options, braille::unicode_to_ascii, translate};

fn show(input: &str, from: Notation, to: Notation, options: &Options) {
	let t = translate(input, from, to, options);
	println!("{from} {input}");
	if to == Notation::Nemeth {
		println!("  {to}: {}  ({})", t.text(), unicode_to_ascii(t.text()));
	} else {
		println!("  {to}: {}", t.text());
	}
	if t.is_clean() {
		println!("  no diagnostics");
	}
	for diagnostic in t.diagnostics() {
		println!("  {}: {}", diagnostic.class(), diagnostic.message);
		for alternative in &diagnostic.alternatives {
			println!("    or: {alternative}");
		}
	}
	println!();
}

fn main() {
	use Notation::{Latex, MathMl, Nemeth};

	let mut options = Options::default();
	// Leave the namespace off the `<math>` element to keep the lines short.
	options.mathml.xmlns = false;

	println!("== Complete expressions ==\n");
	show(r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}", Latex, Nemeth, &options);
	show("⠭⠀⠨⠅⠀⠹⠤⠃⠬⠤⠜⠃⠘⠆⠐⠤⠲⠁⠉⠻⠌⠆⠁⠼", Nemeth, Latex, &options);
	show("⠜⠭⠘⠆⠐⠬⠽⠘⠆⠐⠻", Nemeth, MathMl, &options);
	show("<math><msub><mi>a</mi><mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow></msub></math>", MathMl, Nemeth, &options);
	show("<math><mroot><mi>x</mi><mn>3</mn></mroot></math>", MathMl, Latex, &options);

	println!("== Unfinished input ==\n");
	// A fraction whose line has been typed and whose denominator has not.
	show("⠹⠂⠌", Nemeth, Latex, &options);
	// A radical with no termination indicator yet: unfinished, and also
	// possibly a radical sign printed with no bar over what follows.
	show("⠜⠭⠬⠂", Nemeth, Latex, &options);
	// LaTeX cut off inside two constructs at once.
	show(r"\frac{1}{\sqrt{x", Latex, Nemeth, &options);
	// A command that is not finished being typed.
	show(r"x+\sq", Latex, Nemeth, &options);
	// MathML cut off in the middle of an element.
	show("<math><msup><mi>x</mi><mn>2", MathMl, Nemeth, &options);

	println!("== Input with something wrong, or outside the subset ==\n");
	// A closing parenthesis with nothing to close.
	show("a+b)", Latex, Nemeth, &options);
	// Digits with no numeric indicator.
	show("⠂⠬⠆", Nemeth, Latex, &options);
	// A command the library does not handle.
	show(r"\int x", Latex, Nemeth, &options);
	// A MathML element it does not handle.
	show("<math><mtext>if</mtext><mi>x</mi></math>", MathMl, Latex, &options);
}
