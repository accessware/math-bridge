//! Tree to LaTeX.
//!
//! The output is compact and conventional: `x^2`, `x_{12}`, `\frac{1}{2}`,
//! `\sqrt[3]{x}`. A script is written without braces only when it is a
//! single digit or letter, which is also the only case in which TeX would
//! read it back the same way.

use super::{command_for_identifier, command_for_operator};
use crate::{
	Notation, Options, Rendered, Unclosed,
	bars::{Place, ends_operand, is_bar_group},
	diag::DiagnosticCode,
	map::Part,
	sink::Writer,
	symbols::{
		self as sym, OperatorClass, is_function_name, is_grouped_number, leading_primes, operator_class, prime_count,
		single_char,
	},
	tree::{Node, NodeId, NodeKind, Slot},
};

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let mut r = Renderer {
		w: Writer::new(),
		after_word: false,
		after_digit: false,
		after_function: false,
		place: Place::default(),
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
	/// The last thing written was a function name such as `\sin`. A numeral
	/// or a command written next gets a space before it: TeX does not need
	/// one, but `\sin 2x` is how people write it.
	after_function: bool,
	/// Where the node written next stands, as far as vertical bars care.
	place: Place,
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
		let letter = text.starts_with(|c: char| c.is_ascii_alphabetic());
		let needs_space = self.after_word && letter;
		let reads_better = self.after_function && (letter || is_control_word(text));
		if needs_space || reads_better {
			self.w.push(" ", node, Part::Extra, "space");
		}
		self.w.push(text, node, part, label);
		self.after_word = is_control_word(text);
		self.after_digit = false;
		self.after_function = false;
	}

	fn problem(&mut self, node: &Node, message: String) {
		self.w.diag(DiagnosticCode::NotRepresentable, node.id, message);
	}

	fn items(&mut self, row: &Node, height: usize) {
		match row.row_items() {
			Some(items) => self.row(items, height + 1),
			None => self.node(row, height),
		}
	}

	/// The items of a row that begins at `self.place`.
	fn row(&mut self, items: &[Node], height: usize) {
		let mut place = std::mem::take(&mut self.place);
		for item in items {
			self.place = place;
			self.node(item, height);
			place.pass(item);
		}
		self.place = Place::default();
	}

	fn node(&mut self, node: &Node, height: usize) {
		if height > self.max_height {
			let message = "this part of the tree is nested too deeply and was left out".to_string();
			self.w.diag(DiagnosticCode::NestingTooDeep, node.id, message);
			return;
		}
		let place = std::mem::take(&mut self.place);
		match &node.kind {
			NodeKind::Row(_) => {
				self.place = place;
				self.items(node, height);
			}
			NodeKind::Number(text) => {
				let digits_and_points = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit() || b == b'.');
				if digits_and_points || is_grouped_number(text) {
					if self.after_digit || self.after_function {
						self.w.push(" ", node.id, Part::Extra, "space");
					}
					for (i, c) in text.chars().enumerate() {
						// A comma that groups digits is written `{,}`, so that
						// TeX does not set it as punctuation.
						let (written, label) = match c {
							',' => ("{,}".to_string(), "comma"),
							'.' => (".".to_string(), "decimal point"),
							c => (c.to_string(), "digit"),
						};
						self.w.push(&written, node.id, Part::Char(i as u32), label);
					}
					self.after_word = false;
					self.after_digit = true;
					self.after_function = false;
				} else {
					self.problem(
						node,
						format!("the numeral {text:?} cannot be written in LaTeX as it stands and was left out"),
					);
				}
			}
			NodeKind::Identifier(text) if is_function_name(text) => {
				// Each function name has a command of the same name.
				self.put(&format!("\\{text}"), node.id, Part::Atom, "function name");
				self.after_function = true;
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
				// `|` serves if it will be read as it is meant: see `bars`.
				// Otherwise `\lvert` and `\rvert` say which way it faces.
				let plain_bars = is_bar_group(node)
					&& body.row_items().is_some_and(ends_operand)
					&& !place.doubtful()
					&& !(place.in_bars && place.after_operand);
				let delimiter = |print: &str, sided: &'static str| match print {
					sym::BAR if plain_bars => Some("|"),
					sym::BAR => Some(sided),
					_ => delimiter(print),
				};
				if close.as_ref().is_some_and(|close| (close == sym::BAR) != (open == sym::BAR)) {
					self.problem(
						node,
						"a vertical bar paired with another delimiter will not be read as a pair".into(),
					);
				}
				match delimiter(open, "\\lvert") {
					Some(text) => self.put(text, node.id, Part::Open, "left delimiter"),
					None => self.problem(node, format!("the delimiter {open:?} is not supported and was left out")),
				}
				self.place = Place::inside(open);
				self.items(body, height + 1);
				if let Some(close) = close {
					match delimiter(close, "\\rvert") {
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
				} else {
					self.place = place;
				}
				self.node(base, height + 1);
				if braces {
					self.put("}", base.id, Part::Extra, "right brace");
				}
				// Primes that begin the superscript are written `'`, which TeX
				// reads as `^\prime` and joins to a `^` that follows.
				let sup_items = sup.as_deref().and_then(Node::row_items).unwrap_or(&[]);
				let primes = leading_primes(sup_items);
				for prime in &sup_items[..primes] {
					let count = match &prime.kind {
						NodeKind::Operator(op) => prime_count(op),
						_ => 0,
					};
					self.put(&"'".repeat(count), prime.id, Part::Atom, "prime");
				}
				if let Some(sub) = sub {
					self.script("_", Slot::Subscript, sub, node.id, height);
				}
				match sup {
					Some(_) if primes > 0 => {
						if primes < sup_items.len() {
							self.script_items("^", Slot::Superscript, &sup_items[primes..], node.id, height);
						}
					}
					Some(sup) => self.script("^", Slot::Superscript, sup, node.id, height),
					None => {}
				}
				// `\sin^2 x`, not `\sin^2x`.
				self.after_function = matches!(&base.kind, NodeKind::Identifier(t) if is_function_name(t));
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
		match script.row_items() {
			Some(items) => self.script_items(mark, slot, items, id, height),
			None => {
				let label = if slot == Slot::Subscript { "subscript mark" } else { "superscript mark" };
				self.put(mark, id, Part::Before(slot), label);
				self.put("{", id, Part::Extra, "left brace");
				self.node(script, height + 1);
				self.put("}", id, Part::After(slot), "right brace");
			}
		}
	}

	fn script_items(&mut self, mark: &str, slot: Slot, items: &[Node], id: NodeId, height: usize) {
		let label = if slot == Slot::Subscript { "subscript mark" } else { "superscript mark" };
		self.put(mark, id, Part::Before(slot), label);
		if let [only] = items
			&& is_single_token(only)
		{
			self.node(only, height + 2);
			return;
		}
		self.put("{", id, Part::Extra, "left brace");
		self.row(items, height + 2);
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
		} else if prime_count(op) > 1 {
			self.put(&"\\prime".repeat(prime_count(op)), node.id, Part::Atom, "operator command");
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
