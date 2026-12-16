//! Homework of every kind (`tests/support/homework.rs`), through every
//! notation and back.

#[path = "support/homework.rs"]
mod homework;

use homework::{HOMEWORK, KNOWN};
use math_bridge::{Notation, Options, parse, translate};

const NOTATIONS: [Notation; 7] = [
	Notation::Nemeth,
	Notation::Ueb,
	Notation::Latex,
	Notation::MathMl,
	Notation::Omml,
	Notation::AsciiMath,
	Notation::UnicodeMath,
];

/// Each is read without a problem, written in every notation without a
/// problem, and read back from each as the same tree.
#[test]
fn homework_goes_through_every_notation_and_back() {
	let options = Options::default();
	let mut failures = Vec::new();
	for &(subject, latex) in HOMEWORK {
		let known = KNOWN.iter().any(|&(entry, _)| entry == latex);
		let before = failures.len();
		check(subject, latex, &options, &mut failures);
		if known {
			if failures.len() == before {
				failures.push(format!("{subject}: {latex} is listed as known, but comes back as it was"));
			} else {
				failures.truncate(before);
			}
		}
	}
	for &(latex, _) in KNOWN {
		if !HOMEWORK.iter().any(|&(_, entry)| entry == latex) {
			failures.push(format!("{latex} is listed as known, but is not homework"));
		}
	}
	assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

fn check(subject: &str, latex: &str, options: &Options, failures: &mut Vec<String>) {
	let print = parse(latex, Notation::Latex, options);
	if !print.diagnostics.is_empty() {
		failures.push(format!("{subject}: {latex} was read with {:?}", messages(&print.diagnostics)));
		return;
	}
	for notation in NOTATIONS {
		let t = translate(latex, Notation::Latex, notation, options);
		if !t.rendered.diagnostics.is_empty() {
			failures.push(format!(
				"{subject}: {latex} in {notation:?} is {:?}, with {:?}",
				t.text(),
				messages(&t.rendered.diagnostics)
			));
		}
		let back = parse(t.text(), notation, options);
		if !back.tree.same_structure(&print.tree) {
			failures.push(format!(
				"{subject}: {latex} in {notation:?} is {:?}, which is read as {}, not {}",
				t.text(),
				back.tree,
				print.tree
			));
		} else if !back.diagnostics.is_empty() {
			failures.push(format!(
				"{subject}: {latex} in {notation:?} is {:?}, which is read with {:?}",
				t.text(),
				messages(&back.diagnostics)
			));
		}
	}
}

fn messages(diagnostics: &[math_bridge::Diagnostic]) -> Vec<String> {
	diagnostics.iter().map(ToString::to_string).collect()
}
