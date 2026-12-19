//! Homework of every kind (`tests/support/homework.rs`), through every notation and back.

#[path = "support/homework.rs"]
mod homework;

use homework::{HOMEWORK, KNOWN};
use mathbridge::{Notation, Options, parse, translate};

const NOTATIONS: [Notation; 7] = [
	Notation::Nemeth,
	Notation::Ueb,
	Notation::Latex,
	Notation::MathMl,
	Notation::Omml,
	Notation::AsciiMath,
	Notation::UnicodeMath,
];

/// Each is read without a problem, written in every notation without a problem, and read back from each as the same tree.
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
		if !t.rendered().diagnostics.is_empty() {
			failures.push(format!(
				"{subject}: {latex} in {notation:?} is {:?}, with {:?}",
				t.text(),
				messages(&t.rendered().diagnostics)
			));
		}
		let back = parse(t.text(), notation, options);
		if !back.tree().same_structure(print.tree()) {
			failures.push(format!(
				"{subject}: {latex} in {notation:?} is {:?}, which is read as {}, not {}",
				t.text(),
				back.tree(),
				print.tree()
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

fn messages(diagnostics: &[mathbridge::Diagnostic]) -> Vec<String> {
	diagnostics.iter().map(ToString::to_string).collect()
}

/// How many characters have to be taken out of `a` and put in to make it `b`. None is counted as changed into another, so what is kept of `a` counts, wherever it is.
fn distance(a: &str, b: &str) -> usize {
	let b: Vec<char> = b.chars().collect();
	let mut row: Vec<usize> = (0..=b.len()).collect();
	for (i, x) in a.chars().enumerate() {
		let mut diagonal = row[0];
		row[0] = i + 1;
		for (j, y) in b.iter().enumerate() {
			let kept = if x == *y { diagonal } else { usize::MAX };
			let next = kept.min(row[j] + 1).min(row[j + 1] + 1);
			diagonal = row[j + 1];
			row[j + 1] = next;
		}
	}
	row[b.len()]
}

/// An edit to the braille of homework, one cell deleted, inserted, or replaced anywhere, is carried to the LaTeX by changing it where the edit makes a difference, and not by writing it anew. Each is tried on the LaTeX as written here and with spaces around `=` and `+`, which a translation does not write.
///
/// Whether a merged text says what the braille does is what [`Linked`] itself checks. What is checked here, apart from that, is that a merge changes what the author wrote, spaces aside, no more than writing it anew would, and does not double a space, and that few edits are carried by writing it anew. Most of those that are come from an expression that is listed in `KNOWN`, or from an edit that leaves the braille malformed.
#[test]
fn braille_edits_to_homework_keep_the_latex_as_written() {
	use mathbridge::{Change, Linked, Side};
	// The number of edits carried by writing the LaTeX anew when this was written. It may only go down.
	const REWRITTEN: usize = 70;
	let options = Options::default();
	let mut rewritten = Vec::new();
	let mut lost = Vec::new();
	let mut merged = 0;
	for (_, latex) in HOMEWORK {
		let spaced = latex.replace('=', " = ").replace('+', " + ");
		for print in [latex.to_string(), spaced] {
			for code in [Notation::Nemeth, Notation::Ueb] {
				let mut linked = Linked::new(code, Notation::Latex, options.clone());
				linked.set_text(Side::Second, &print);
				let braille: Vec<char> = linked.text(Side::First).chars().collect();
				for at in 0..=braille.len() {
					let mut edits = vec![[&braille[..at], &['⠭'][..], &braille[at..]].concat()];
					if at < braille.len() {
						edits.push([&braille[..at], &braille[at + 1..]].concat());
						edits.push([&braille[..at], &['⠭'][..], &braille[at + 1..]].concat());
					}
					for edited in edits {
						let edited: String = edited.into_iter().collect();
						let mut copy = linked.clone();
						let change = copy.set_text(Side::First, &edited);
						let case = || {
							format!(
								"{code} {:?} -> {edited:?}, LaTeX {print:?} -> {:?}",
								linked.text(Side::First),
								copy.text(Side::Second)
							)
						};
						match change {
							Change::Rewritten => rewritten.push(case()),
							Change::Merged => {
								merged += 1;
								let anew = translate(&edited, code, Notation::Latex, linked.options())
									.rendered()
									.text()
									.to_string();
								let merged = copy.text(Side::Second);
								// Spaces are the author's to keep, and where a translation has one too there should not be two.
								let bare = |s: &str| s.replace(char::is_whitespace, "");
								if distance(&bare(&print), &bare(merged)) > distance(&bare(&print), &bare(&anew))
									|| merged.contains("  ") && !print.contains("  ")
								{
									lost.push(format!("{} rather than {anew:?}", case()));
								}
							}
							Change::None => {}
						}
					}
				}
			}
		}
	}
	assert!(merged > 30_000, "only {merged} edits were merged");
	assert!(
		lost.is_empty(),
		"{} merges changed the LaTeX more than writing it anew:\n{}",
		lost.len(),
		lost[..lost.len().min(20)].join("\n")
	);
	assert!(
		rewritten.len() <= REWRITTEN,
		"{} edits rewrote the LaTeX, more than {REWRITTEN}:\n{}",
		rewritten.len(),
		rewritten[..rewritten.len().min(20)].join("\n")
	);
	if rewritten.len() < REWRITTEN {
		println!("{} edits rewrote the LaTeX: lower REWRITTEN to that", rewritten.len());
	}
}
