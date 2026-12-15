//! What the web page needs of `math-bridge`, in terms that JavaScript has.
//!
//! The page has two texts, the braille and the LaTeX of one expression. Positions
//! in them are counted as JavaScript counts them, in UTF-16 units.

use math_bridge::{
	Change, DiagnosticClass, Linked, Notation, OffsetUnit, Options, Side,
	text::{convert_offset, floor_char_boundary},
};
use wasm_bindgen::prelude::wasm_bindgen;

/// How many edits can be undone.
const MAX_HISTORY: usize = 500;

/// The two texts, and what they were before.
#[wasm_bindgen]
pub struct Editor {
	linked: Linked,
	past: Vec<Linked>,
	future: Vec<Linked>,
}

/// Something to tell the person who is typing.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Problem {
	/// `incomplete`, `ambiguous`, `unsupported`, or `malformed`.
	pub class: String,
	/// A sentence.
	pub message: String,
	/// Where it is in the text.
	pub start: usize,
	/// Where it ends.
	pub end: usize,
}

fn side(braille: bool) -> Side {
	if braille { Side::First } else { Side::Second }
}

fn linked(code: &str) -> Linked {
	let code = if code == "ueb" { Notation::Ueb } else { Notation::Nemeth };
	Linked::new(code, Notation::Latex, Options::default())
}

fn name(change: Change) -> String {
	match change {
		Change::None => "none",
		Change::Merged => "merged",
		Change::Rewritten => "rewritten",
	}
	.to_string()
}

#[wasm_bindgen]
impl Editor {
	/// Two empty texts. `code` is `nemeth` or `ueb`.
	#[wasm_bindgen(constructor)]
	pub fn new(code: &str) -> Editor {
		Editor { linked: linked(code), past: Vec::new(), future: Vec::new() }
	}

	fn remember(&mut self) {
		self.future.clear();
		self.past.push(self.linked.clone());
		if self.past.len() > MAX_HISTORY {
			self.past.remove(0);
		}
	}

	/// The braille code, `nemeth` or `ueb`.
	pub fn code(&self) -> String {
		self.linked.parsed(Side::First).notation.name().to_string()
	}

	/// Changes to another braille code, and writes the braille anew in it.
	pub fn set_code(&mut self, code: &str) {
		if code == self.code() {
			return;
		}
		self.remember();
		let latex = self.linked.text(Side::Second).to_string();
		self.linked = linked(code);
		self.linked.set_text(Side::Second, &latex);
	}

	/// The braille, or the LaTeX.
	pub fn text(&self, braille: bool) -> String {
		self.linked.text(side(braille)).to_string()
	}

	/// Replaces one of the texts, and carries the change to the other. Says what
	/// became of that: `none`, `merged`, or `rewritten`.
	pub fn set_text(&mut self, braille: bool, text: &str) -> String {
		if self.linked.text(side(braille)) == text {
			return name(Change::None);
		}
		self.remember();
		name(self.linked.set_text(side(braille), text))
	}

	/// Puts back both texts, as a link to the page has them.
	pub fn restore(&mut self, code: &str, braille: &str, latex: &str) -> String {
		self.remember();
		self.linked = linked(code);
		name(self.linked.restore(braille, latex))
	}

	/// Takes back the last change. False if there is none.
	pub fn undo(&mut self) -> bool {
		let Some(before) = self.past.pop() else { return false };
		self.future.push(std::mem::replace(&mut self.linked, before));
		true
	}

	/// Makes the last change that was taken back again. False if there is none.
	pub fn redo(&mut self) -> bool {
		let Some(after) = self.future.pop() else { return false };
		self.past.push(std::mem::replace(&mut self.linked, after));
		true
	}

	/// Where a cursor in one text belongs in the other.
	pub fn locate(&self, braille: bool, offset: usize) -> usize {
		let (this, that) = (self.linked.text(side(braille)), self.linked.text(side(!braille)));
		let offset = convert_offset(this, offset, OffsetUnit::Utf16, OffsetUnit::Utf8).unwrap_or(this.len());
		let there = self.linked.locate(side(braille), offset).map_or(that.len(), |mapped| mapped.offset);
		to_utf16(that, there)
	}

	/// What there is to say about one of the texts, and about carrying it to the
	/// other.
	pub fn problems(&self, braille: bool) -> Vec<Problem> {
		let text = self.linked.text(side(braille));
		let mut problems: Vec<Problem> = Vec::new();
		for diagnostic in self.linked.diagnostics(side(braille)) {
			let span = diagnostic.span.unwrap_or_default();
			let mut message = diagnostic.message.clone();
			if diagnostic.class() == DiagnosticClass::Ambiguous && !diagnostic.alternatives.is_empty() {
				message += &format!(" (or: {})", diagnostic.alternatives.join("; "));
			}
			let problem = Problem {
				class: diagnostic.class().name().to_string(),
				message,
				start: to_utf16(text, span.start),
				end: to_utf16(text, span.end),
			};
			// What was not understood is also reported as left out of the other text.
			let same = |p: &Problem| (&p.class, p.start, p.end) == (&problem.class, problem.start, problem.end);
			if !problems.iter().any(same) {
				problems.push(problem);
			}
		}
		problems
	}

	/// True if the braille is just what the LaTeX translates to, so that a link
	/// needs only the LaTeX.
	pub fn braille_follows(&self) -> bool {
		let latex = self.linked.parsed(Side::Second);
		latex.render(self.linked.parsed(Side::First).notation, self.linked.options()).text == self.text(true)
	}

	/// The expression in MathML, as one of the texts has it.
	pub fn mathml(&self, braille: bool) -> String {
		self.linked.parsed(side(braille)).render(Notation::MathMl, self.linked.options()).text
	}
}

fn to_utf16(text: &str, offset: usize) -> usize {
	let offset = floor_char_boundary(text, offset);
	convert_offset(text, offset, OffsetUnit::Utf8, OffsetUnit::Utf16).unwrap_or(0)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn both_texts_can_be_edited() {
		let mut editor = Editor::new("nemeth");
		assert_eq!(editor.set_text(false, r"\dfrac{1}{2}"), "merged");
		assert_eq!(editor.text(true), "⠹⠂⠌⠆⠼");
		assert_eq!(editor.set_text(true, "⠹⠂⠌⠒⠼"), "merged");
		assert_eq!(editor.text(false), r"\dfrac{1}{3}");
		assert!(editor.mathml(true).contains("<mfrac>"));
		assert!(editor.braille_follows());
		editor.set_text(true, "⠹⠂⠌⠒⠼⠀");
		assert!(!editor.braille_follows(), "a space of its own");
	}

	#[test]
	fn positions_are_in_utf16() {
		let mut editor = Editor::new("nemeth");
		editor.set_text(false, r"\frac{1}{2}");
		assert_eq!(editor.locate(true, 2), 7);
		assert_eq!(editor.locate(false, 7), 2);
		assert_eq!(editor.locate(false, 999), 5);
		editor.set_text(true, "⠹⠂⠌");
		let problems = editor.problems(true);
		assert!(problems.iter().all(|p| p.class == "incomplete" && p.end <= 3), "{problems:?}");
	}

	#[test]
	fn a_change_can_be_undone_and_made_again() {
		let mut editor = Editor::new("nemeth");
		assert!(!editor.undo());
		editor.set_text(false, "x");
		editor.set_text(false, "x");
		editor.set_code("ueb");
		editor.set_text(false, "x^2");
		assert!(editor.undo() && editor.undo());
		assert_eq!((editor.code().as_str(), editor.text(false).as_str()), ("nemeth", "x"));
		assert!(editor.redo() && editor.redo() && !editor.redo());
		assert_eq!((editor.code().as_str(), editor.text(false).as_str()), ("ueb", "x^2"));
	}

	#[test]
	fn one_fault_is_reported_once() {
		let mut editor = Editor::new("nemeth");
		editor.set_text(false, r"\mathbb{R}");
		assert_eq!(editor.problems(false).len(), 1);
	}
}
