//! Tree to LaTeX.
//!
//! The output is compact and conventional: `x^2`, `x_{12}`, `\frac{1}{2}`,
//! `\sqrt[3]{x}`. A script is written without braces only when it is a
//! single digit or letter, which is also the only case in which TeX would
//! read it back the same way.

use super::{command_for_identifier, command_for_operator};
use crate::{
	Notation, Options, Rendered, Unclosed,
	diag::DiagnosticCode,
	map::Part,
	sink::Writer,
	symbols::{self as sym, OperatorClass, operator_class, single_char},
	tree::{Node, NodeId, NodeKind, Slot},
};

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let mut r = Renderer {
		w: Writer::new(),
		after_word: false,
		after_digit: false,
		close_unclosed: options.latex.unclosed == Unclosed::Close,
		max_height: options.limits.max_tree_height(),
	};
	r.node(tree, 1);
	r.w.finish(Notation::Latex)
}

struct Renderer {
	w: Writer,
	/// The last thing written was a control word such as `\alpha`, so a
	/// letter written next needs a space before it.
	after_word: bool,
	/// The last thing written was a numeral, so a numeral written next needs
	/// a space before it to stay a numeral of its own. This also keeps
	/// `c_0 10` from being written `c_010`, which TeX reads correctly and
	/// people do not.
	after_digit: bool,
	close_unclosed: bool,
	max_height: usize,
}

fn is_control_word(text: &str) -> bool {
	text.strip_prefix('\\').is_some_and(|name| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphabetic()))
}

/// True if a script holding only `node` can be written without braces.
fn is_single_token(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Number(t) => t.len() == 1 && t.as_bytes()[0].is_ascii_digit(),
		NodeKind::Identifier(t) => {
			single_char(t).is_some_and(|c| c.is_ascii_alphabetic()) || command_for_identifier(t).is_some()
		}
		_ => false,
	}
}

impl Renderer {
	fn put(&mut self, text: &str, node: NodeId, part: Part, label: &'static str) {
		if self.after_word && text.starts_with(|c: char| c.is_ascii_alphabetic()) {
			self.w.push(" ", node, Part::Extra, "space");
		}
		self.w.push(text, node, part, label);
		self.after_word = is_control_word(text);
		self.after_digit = false;
	}

	fn problem(&mut self, node: &Node, message: String) {
		self.w.diag(DiagnosticCode::NotRepresentable, node.id, message);
	}

	fn items(&mut self, row: &Node, height: usize) {
		match row.row_items() {
			Some(items) => {
				for item in items {
					self.node(item, height + 1);
				}
			}
			None => self.node(row, height),
		}
	}

	fn node(&mut self, node: &Node, height: usize) {
		if height > self.max_height {
			let message = "this part of the tree is nested too deeply and was left out".to_string();
			self.w.diag(DiagnosticCode::NestingTooDeep, node.id, message);
			return;
		}
		match &node.kind {
			NodeKind::Row(_) => self.items(node, height),
			NodeKind::Number(text) => {
				if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit() || b == b'.' || b == b',') {
					if self.after_digit {
						self.w.push(" ", node.id, Part::Extra, "space");
					}
					self.w.push_chars(text, node.id, "digit");
					self.after_word = false;
					self.after_digit = true;
				} else {
					self.problem(
						node,
						format!("the numeral {text:?} cannot be written in LaTeX as it stands and was left out"),
					);
				}
			}
			NodeKind::Identifier(text) => match single_char(text) {
				Some(c) if c.is_ascii_alphabetic() => self.put(text, node.id, Part::Atom, "letter"),
				Some(c) => match command_for_identifier(text) {
					Some(name) => self.put(&format!("\\{name}"), node.id, Part::Atom, "letter command"),
					None if c.is_alphabetic() => {
						// Capital Greek letters that look like Latin ones
						// (and letters of other alphabets) have no command.
						self.put(text, node.id, Part::Atom, "letter");
						self.problem(
							node,
							format!(
								"LaTeX has no command for {text:?}; it was written as the character itself, which needs a Unicode-aware engine"
							),
						);
					}
					None => self.problem(node, format!("{text:?} is not a letter and was left out")),
				},
				None => self.problem(node, format!("the multi-letter name {text:?} is not supported and was left out")),
			},
			NodeKind::Operator(op) => self.operator(node, op),
			NodeKind::Group { open, body, close } => {
				match delimiter(open) {
					Some(text) => self.put(text, node.id, Part::Open, "left delimiter"),
					None => self.problem(node, format!("the delimiter {open:?} is not supported and was left out")),
				}
				self.items(body, height + 1);
				if let Some(close) = close {
					match delimiter(close) {
						Some(text) => self.put(text, node.id, Part::Close, "right delimiter"),
						None => {
							self.problem(node, format!("the delimiter {close:?} is not supported and was left out"))
						}
					}
				}
			}
			NodeKind::Fraction { numerator, denominator, closed } => {
				self.put("\\frac", node.id, Part::Open, "fraction command");
				self.put("{", node.id, Part::Before(Slot::Numerator), "left brace");
				self.items(numerator, height + 1);
				self.put("}", node.id, Part::After(Slot::Numerator), "right brace");
				if denominator.is_some() || self.close_unclosed {
					self.put("{", node.id, Part::Before(Slot::Denominator), "left brace");
					if let Some(denominator) = denominator {
						self.items(denominator, height + 1);
					}
					if *closed || self.close_unclosed {
						self.put("}", node.id, Part::Close, "right brace");
					}
				}
			}
			NodeKind::Radical { index, radicand, closed } => {
				self.put("\\sqrt", node.id, Part::Open, "root command");
				if let Some(index) = index {
					self.put("[", node.id, Part::Before(Slot::Index), "left bracket");
					self.items(index, height + 1);
					self.put("]", node.id, Part::After(Slot::Index), "right bracket");
				}
				self.put("{", node.id, Part::Before(Slot::Radicand), "left brace");
				self.items(radicand, height + 1);
				if *closed || self.close_unclosed {
					self.put("}", node.id, Part::Close, "right brace");
				}
			}
			NodeKind::Scripts { base, sub, sup } => {
				// A base that is several items, or is itself a scripted
				// expression, needs braces to stay one base.
				let braces = matches!(base.kind, NodeKind::Row(_) | NodeKind::Scripts { .. });
				if braces {
					self.put("{", base.id, Part::Extra, "left brace");
				}
				self.node(base, height + 1);
				if braces {
					self.put("}", base.id, Part::Extra, "right brace");
				}
				if let Some(sub) = sub {
					self.script("_", Slot::Subscript, sub, node.id, height);
				}
				if let Some(sup) = sup {
					self.script("^", Slot::Superscript, sup, node.id, height);
				}
			}
			NodeKind::Unknown { notation: Notation::Latex, text } => {
				self.put(text, node.id, Part::Atom, "unrecognized")
			}
			NodeKind::Unknown { notation, text } => {
				self.problem(node, format!("{text:?} was not understood as {notation} and was left out of the LaTeX"));
			}
		}
	}

	fn script(&mut self, mark: &str, slot: Slot, script: &Node, id: NodeId, height: usize) {
		let label = if slot == Slot::Subscript { "subscript mark" } else { "superscript mark" };
		self.put(mark, id, Part::Before(slot), label);
		if let Some([only]) = script.row_items()
			&& is_single_token(only)
		{
			self.node(only, height + 2);
			return;
		}
		self.put("{", id, Part::Extra, "left brace");
		self.items(script, height + 1);
		self.put("}", id, Part::After(slot), "right brace");
	}

	fn operator(&mut self, node: &Node, op: &str) {
		if op == sym::MINUS {
			self.put("-", node.id, Part::Atom, "operator");
		} else if let Some(name) = command_for_operator(op).filter(|_| op != "<" && op != ">") {
			self.put(&format!("\\{name}"), node.id, Part::Atom, "operator command");
		} else if let Some(text) = delimiter(op) {
			self.put(text, node.id, Part::Atom, "delimiter");
		} else if matches!(op, "+" | "=" | "<" | ">" | "/" | "!" | "," | ";" | ":" | "*" | "|" | ".") {
			self.put(op, node.id, Part::Atom, "operator");
		} else if operator_class(op) != OperatorClass::Invisible {
			self.problem(node, format!("the sign {op:?} is not supported and was left out"));
		}
	}
}

/// How a delimiter is written.
fn delimiter(print: &str) -> Option<&'static str> {
	match print {
		"(" => Some("("),
		")" => Some(")"),
		"[" => Some("["),
		"]" => Some("]"),
		"{" => Some("\\{"),
		"}" => Some("\\}"),
		_ => None,
	}
}
