//! Tree to UEB.
//!
//! Rendering happens in two steps.
//!
//! 1. [`Linearizer`] flattens the tree into [`Token`]s, one per sign, and decides everything that depends on structure: which fractions are simple numeric ones, where braille grouping indicators go, and where there are spaces.
//! 2. [`emit`] writes the tokens out and adds the capitals indicators and the grade 1 indicators. GTM 1.7.3 chooses the latter by counting: how many symbols need one in each symbols-sequence (what stands between two spaces), and in how many symbols-sequences any does.
//!
//! What was written is then read back. If it would be read as something else, or the reader would have to guess, the output says so. That finds every such case, where foreseeing them one by one would miss some.

mod modifiers;
mod words;

use super::{
	contractions::{self, Place},
	symbols::{self as ueb, BRACKETS, Misreading, PUNCTUATION, SIGNS, Sign, cells, misreading, sign_for},
};
use crate::{
	Notation, Options, Rendered, Unclosed,
	bars::{ends_operand, such_that_is_due},
	braille::{BrailleEncoding, Cell},
	diag::DiagnosticCode,
	double_bars,
	faces::{self, Face},
	left::is_left_script,
	letters,
	map::Part,
	modified::{self, is_modified_numeral},
	notations::read_back::{Notices, read_back},
	sink::Writer,
	symbols::{
		self as sym, OperatorClass, is_degree, is_function_name, is_grouped_number, is_numeral_start, is_primes,
		leading_primes, operator_class, prime_count, single_char,
	},
	tree::{Node, NodeId, NodeIds, NodeKind, Slot},
	words::ends_in_text,
};

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let split = double_bars::split(tree);
	let mut lin = Linearizer {
		tokens: Vec::new(),
		problems: Vec::new(),
		incomplete: false,
		baseline: true,
		tail: options.ueb.unclosed == Unclosed::AsTyped,
		after_operand: false,
		after_number: false,
		digits_follow: false,
		after_word: None,
		after_unit: false,
		// Splitting double bars makes the tree taller.
		max_height: options.limits.max_tree_height() + (split.depth() - tree.depth()),
		unclosed: options.ueb.unclosed,
		two_dashes: has(tree, sym::DASH) && has(tree, sym::EM_DASH),
	};
	lin.node(&split, 1);
	let Linearizer { tokens, problems, incomplete, .. } = lin;
	let mut writer = Writer::new();
	emit(tokens, tree.id, options, &mut writer);
	// What was closed for the sake of the display is not the tree that was given, so there is nothing to compare.
	let lossless = problems.is_empty() && (!incomplete || options.ueb.unclosed == Unclosed::AsTyped);
	for (code, node, message) in problems {
		writer.diag(code, node, message);
	}
	let mut rendered = writer.finish(Notation::Ueb);
	if lossless {
		read_back(tree, &mut rendered, options, Notices::Report, super::parser::parse);
	}
	rendered
}

fn has(tree: &Node, sign: &str) -> bool {
	let mut found = false;
	tree.walk(&mut |node| found |= matches!(&node.kind, NodeKind::Operator(op) if op == sign));
	found
}

/// What a token is, as far as its neighbours care.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
	/// A letter: its cell, and which alphabet and case it is in.
	Letter {
		greek: bool,
		capital: bool,
	},
	Function(&'static str),
	/// A piece of a contracted word: its letters. Where grade 1 mode is in effect it is written as those letters.
	Contracted(&'static str),
	/// A sign that stands for a thing, as the empty set does, or one that comes before what it applies to, as a quantifier does.
	Symbol,
	NumericIndicator,
	/// A digit, or a point, comma, or fraction line in a numeral.
	Digit,
	/// A sign of operation.
	Operation,
	Comparison,
	Comma,
	/// Another mark of punctuation, or a ratio sign.
	Punctuation,
	OpenQuote,
	CloseQuote,
	Dash,
	/// A shape, which has a terminator if something follows it.
	Shape,
	Factorial,
	Percent,
	/// The degree sign, written after what it is on.
	Degree,
	Ellipsis,
	/// A hyphen in a word.
	Hyphen,
	Prime,
	/// A round, square, or curly bracket.
	OpenBracket,
	CloseBracket,
	/// An angle bracket, which is not in the lists of RUEB 2.6.2 and 2.6.3: a letter next to one does not stand alone.
	OpenAngle,
	CloseAngle,
	OpenBar,
	CloseBar,
	/// A fraction, radical, or grouping indicator. Each is also a contraction.
	Open,
	Close,
	FractionLine,
	/// A level indicator, also a contraction.
	Level,
	/// The indicator for what is directly over or under an item.
	Place,
	/// A bar, a dot, or the like, over or under the item before it.
	Mark,
	/// One, two, or three integral signs.
	Integral,
	Space,
	/// Nothing: the end of a script that is one item, so that the letter after it is not taken to be next to the letter in it.
	ItemEnd,
	/// Nothing, or a pair of grouping indicators if something follows: a script with nothing in it.
	EmptyItem,
	/// Cells kept from braille that was not understood.
	Unknown,
}

impl Kind {
	/// True if a space just after this token would serve no purpose.
	fn opens(self) -> bool {
		matches!(
			self,
			Kind::OpenBracket
				| Kind::OpenAngle
				| Kind::OpenQuote
				| Kind::OpenBar
				| Kind::Open
				| Kind::FractionLine
				| Kind::Level
				| Kind::Place
		)
	}

	/// True if a space just before this token would serve no purpose.
	fn closes(self) -> bool {
		matches!(
			self,
			Kind::CloseBracket
				| Kind::CloseAngle
				| Kind::CloseQuote
				| Kind::CloseBar
				| Kind::Close
				| Kind::FractionLine
		)
	}

	/// True if a word after this token has a space before it.
	fn is_operand(self) -> bool {
		!(self.opens()
			|| matches!(
				self,
				Kind::Operation
					| Kind::Comparison
					| Kind::Comma
					| Kind::Punctuation
					| Kind::Dash
					| Kind::Hyphen
					| Kind::Space
			))
	}

	fn is_latin_letter(self) -> bool {
		matches!(self, Kind::Letter { greek: false, .. })
	}
}

struct Token {
	kind: Kind,
	cells: Vec<Cell>,
	node: NodeId,
	part: Part,
	label: &'static str,
	/// The typeface of a letter, whose indicator goes before everything else that is written for it.
	face: Option<Face>,
}

struct Linearizer {
	tokens: Vec<Token>,
	problems: Vec<(DiagnosticCode, NodeId, String)>,
	/// Something in the tree is unfinished.
	incomplete: bool,
	/// Not inside a script or an index. GTM 3.1.3: comparison signs are unspaced when they are not on the baseline, and commas are written the same way here.
	baseline: bool,
	/// Nothing will be written after the node being written.
	tail: bool,
	/// What is being written comes after an operand in its row.
	after_operand: bool,
	/// The item before the one written next is a numeral, or the beginning of one.
	after_number: bool,
	/// The item after the one written next is digits with something over or under them.
	digits_follow: bool,
	/// How many tokens there were after the last word, or its scripts.
	after_word: Option<usize>,
	/// What is being written comes after a quantity and its unit.
	after_unit: bool,
	max_height: usize,
	unclosed: Unclosed,
	/// There are dashes of both lengths.
	two_dashes: bool,
}

impl Linearizer {
	fn unsupported(&mut self, node: &Node, message: String) {
		self.problems.push((DiagnosticCode::NotRepresentable, node.id, message));
	}

	/// The last token that writes something.
	fn last(&self) -> Option<Kind> {
		self.tokens.iter().rev().map(|t| t.kind).find(|&k| k != Kind::ItemEnd)
	}

	fn space(&mut self, node: NodeId) {
		self.tokens.push(Token {
			kind: Kind::Space,
			cells: vec![Cell::BLANK],
			node,
			part: Part::Extra,
			label: "space",
			face: None,
		});
	}

	fn push(&mut self, kind: Kind, cells: Vec<Cell>, node: NodeId, part: Part, label: &'static str) {
		let operand = !(kind.closes()
			|| matches!(
				kind,
				Kind::Operation
					| Kind::Comparison
					| Kind::Comma
					| Kind::Punctuation
					| Kind::Factorial
					| Kind::Percent
					| Kind::Degree
					| Kind::Level
					| Kind::Place
					| Kind::Mark
					| Kind::Prime
					| Kind::Dash
					| Kind::Hyphen
			));
		// The last token itself, not the last one that writes something: a level indicator already separates a function name from what follows its script (GTM 9.5, `log5bx`).
		let directly_after = self.tokens.last().map(|t| t.kind);
		let separate = match kind {
			// GTM 9.3.3: a space between a letter and a function name.
			Kind::Function(_) => {
				self.last().is_some_and(|k| k.is_latin_letter()) || matches!(directly_after, Some(Kind::Function(_)))
			}
			// GTM 9.3.2: a space between a function name and a lower-case Latin letter.
			Kind::Letter { greek: false, capital: false } => matches!(directly_after, Some(Kind::Function(_))),
			// RUEB 7.3.1: an ellipsis is spaced from what is next to it where print does not settle it. Signs of operation are not spaced (GTM 3.1.1). After a digit or a comma the space is also what keeps the first dots out of the numeral.
			Kind::Ellipsis => self.last().is_some_and(|k| !(k.opens() || matches!(k, Kind::Operation | Kind::Dash))),
			// RUEB 7.6.7: an opening quotation mark begins a word.
			Kind::OpenQuote => self.baseline && self.last().is_some_and(Kind::is_operand),
			_ => false,
		};
		let after_word =
			self.after_word == Some(self.tokens.len()) || (self.baseline && directly_after == Some(Kind::CloseQuote));
		if separate || (operand && (after_word || directly_after == Some(Kind::Ellipsis))) {
			self.space(node);
		}
		self.tokens.push(Token { kind, cells, node, part, label, face: None });
	}

	fn sign(&mut self, kind: Kind, sign: &'static Sign, node: NodeId, part: Part) {
		self.push(kind, cells(sign.braille), node, part, sign.name);
	}

	/// Writes with something to follow if `more`.
	fn followed(&mut self, more: bool, write: impl FnOnce(&mut Self)) {
		let tail = self.tail;
		self.tail &= !more;
		write(self);
		self.tail = tail;
	}

	/// True if `script`, written after `before`, will be read as a script on it. It mirrors what the parser takes for a base.
	fn takes_script(&self, before: &Node, script: &Node) -> bool {
		match &before.kind {
			// A subscript and then a superscript are simultaneous.
			NodeKind::Scripts { base, sup, .. } if base.is_empty_row() => {
				sup.is_none() && matches!(script.kind, NodeKind::Scripts { sub: None, .. })
			}
			NodeKind::Operator(op) => {
				op == sym::BAR
					|| !matches!(
						operator_class(op),
						OperatorClass::Sign
							| OperatorClass::Operation
							| OperatorClass::Comparison
							| OperatorClass::Separator
							| OperatorClass::Open
							| OperatorClass::OpenQuote
							| OperatorClass::Invisible
					)
			}
			_ => true,
		}
	}

	fn items(&mut self, items: &[Node], height: usize) {
		for (i, item) in items.iter().enumerate() {
			self.after_operand = ends_operand(&items[..i]);
			self.after_unit = self.baseline && i >= 2 && words::is_unit(&items[i - 2], &items[i - 1]);
			self.after_number = i
				.checked_sub(1)
				.is_some_and(|j| matches!(items[j].kind, NodeKind::Number(_)) || is_modified_numeral(&items[j]));
			self.digits_follow = items.get(i + 1).is_some_and(is_modified_numeral);
			if is_left_script(item)
				&& i > 0
				&& self.takes_script(&items[i - 1], item)
				&& self.tokens.last().is_some_and(|t| t.kind != Kind::Space)
			{
				let message =
					"with no space before it, this will be read as belonging to what is before it".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, item.id, message));
			}
			self.followed(i + 1 < items.len(), |lin| lin.node(item, height));
			if ends_in_text(item) {
				self.after_word = Some(self.tokens.len());
			}
			let unclosed_bar = matches!(&item.kind, NodeKind::Group { open, close: None, .. } if open == sym::BAR);
			if unclosed_bar && self.unclosed == Unclosed::AsTyped && ends_operand(&items[..i]) {
				let message = "with no partner, this left bar will be read as a single one".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, item.id, message));
			}
			// Nothing will be written that shows it is not the first of a pair.
			let single = matches!(&item.kind, NodeKind::Operator(op) if op == sym::BAR);
			// The second half of a double bar is the first one's concern.
			let half = i > 0 && items[i - 1].id == item.id;
			if single && !half && self.tail && !self.after_operand && i + 1 < items.len() {
				let message = "with nothing before it, this bar will be read as the first of a pair".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, item.id, message));
			}
			let such_that = matches!(&item.kind, NodeKind::Operator(op) if op == sym::SUCH_THAT);
			if such_that && self.tail && i + 1 == items.len() && !such_that_is_due(&items[..i]) {
				let message = "with nothing after it, this bar will be read as the first of a pair".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, item.id, message));
			}
		}
	}

	fn node(&mut self, node: &Node, height: usize) {
		let after_number = std::mem::take(&mut self.after_number);
		let digits_follow = std::mem::take(&mut self.digits_follow);
		if height > self.max_height {
			let message = "this part of the tree is nested too deeply and was left out".to_string();
			self.problems.push((DiagnosticCode::NestingTooDeep, node.id, message));
			return;
		}
		match &node.kind {
			NodeKind::Row(items) => self.items(items, height + 1),
			NodeKind::Number(text) if digits_follow && is_numeral_start(text) => self.digits(node, text, true),
			NodeKind::Number(text) => self.number(node, text, true),
			NodeKind::Identifier(text) => self.identifier(node, text),
			NodeKind::Text(text) => self.text(node, text),
			NodeKind::Operator(op) => self.operator(node, op),
			NodeKind::Group { open, body, close } => self.group(node, open, body, close.as_deref(), height),
			NodeKind::Fraction { numerator, denominator, closed } => {
				if *closed
					&& let Some(denominator) = denominator
					&& let (Some(above), Some(below)) = (numeral(numerator), numeral(denominator))
				{
					// GTM 6.1: a simple numeric fraction. Its numeric indicator is all the opening it has.
					let label = "numeric indicator";
					self.push(Kind::NumericIndicator, vec![ueb::NUMERIC], node.id, Part::Open, label);
					self.number(above.0, above.1, false);
					let part = Part::Before(Slot::Denominator);
					self.push(Kind::Digit, vec![ueb::NUMERIC_LINE], node.id, part, "numeric fraction line");
					self.number(below.0, below.1, false);
					return;
				}
				// GTM 6.4.
				let label = "opening fraction indicator";
				self.push(Kind::Open, vec![ueb::FRACTION_OPEN], node.id, Part::Open, label);
				self.followed(*closed || denominator.is_some(), |lin| lin.node(numerator, height + 1));
				if let Some(denominator) = denominator {
					let part = Part::Before(Slot::Denominator);
					self.push(Kind::FractionLine, cells("./"), node.id, part, "general fraction line");
					self.followed(*closed, |lin| lin.node(denominator, height + 1));
				}
				self.incomplete |= !closed || denominator.is_none();
				if *closed || self.unclosed == Unclosed::Close {
					let label = "closing fraction indicator";
					self.push(Kind::Close, vec![ueb::FRACTION_CLOSE], node.id, Part::Close, label);
				}
			}
			NodeKind::Radical { index, radicand, closed } => {
				self.push(Kind::Open, vec![ueb::RADICAL_OPEN], node.id, Part::Open, "open radical");
				if let Some(index) = index {
					// GTM 8.2: the index is written as a superscript. With nothing after it, the index is as open as what it ends in: its closing sign would close that instead.
					let last = !closed && radicand.is_empty_row();
					let open = last && self.tail && index.ends_open();
					self.followed(!last, |lin| lin.script(node.id, index, Slot::Index, !open, height));
				}
				self.followed(*closed, |lin| lin.node(radicand, height + 1));
				self.incomplete |= !closed;
				if *closed || self.unclosed == Unclosed::Close {
					self.push(Kind::Close, vec![ueb::RADICAL_CLOSE], node.id, Part::Close, "close radical");
				}
			}
			NodeKind::Modified { .. } => self.modified(node, after_number, height),
			NodeKind::Scripts { base, sub, sup, open } => {
				self.incomplete |= open.is_some();
				let open = open.filter(|_| self.unclosed == Unclosed::AsTyped);
				self.after_number = after_number;
				self.scripts(node, base, [sub.as_deref(), sup.as_deref()], open, height);
			}
			NodeKind::Unknown { notation: Notation::Ueb, text } => {
				let encoding = BrailleEncoding::detect(text);
				let cells: Vec<Cell> = text.chars().filter_map(|c| encoding.decode(c)).collect();
				if cells.len() < text.chars().count() {
					let message =
						format!("{text:?} contains characters that are not braille cells; they were left out");
					self.unsupported(node, message);
				}
				self.incomplete = true;
				self.push(Kind::Unknown, cells, node.id, Part::Atom, "unknown braille");
			}
			NodeKind::Unknown { notation, text } => {
				let message = format!("{text:?} was not understood as {notation} and was left out of the braille");
				self.unsupported(node, message);
			}
		}
	}

	fn number(&mut self, node: &Node, text: &str, indicator: bool) {
		if !is_grouped_number(text) {
			self.unsupported(node, format!("the numeral {text:?} cannot be written in UEB by this crate"));
			return;
		}
		self.digits(node, text, indicator);
	}

	/// Writes a numeral, or the beginning of one.
	fn digits(&mut self, node: &Node, text: &str, indicator: bool) {
		if indicator {
			let label = "numeric indicator";
			self.push(Kind::NumericIndicator, vec![ueb::NUMERIC], node.id, Part::Extra, label);
		}
		for (i, b) in text.bytes().enumerate() {
			let (cell, label) = match b {
				b'.' => (ueb::POINT, "decimal point"),
				b',' => (ueb::COMMA, "comma in a numeral"),
				digit => (ueb::digit_cell(digit), "digit"),
			};
			self.push(Kind::Digit, vec![cell], node.id, Part::Char(i as u32), label);
		}
	}

	fn identifier(&mut self, node: &Node, text: &str) {
		if let Some(name) = sym::FUNCTION_NAMES.iter().find(|name| **name == text) {
			self.push(Kind::Function(name), cells(name), node.id, Part::Atom, "function name");
		} else if text == sym::EMPTY_SET {
			self.sign(Kind::Symbol, &ueb::EMPTY_SET, node.id, Part::Atom);
		} else if text == sym::INFINITY {
			self.sign(Kind::Symbol, &ueb::INFINITY, node.id, Part::Atom);
		} else if let Some(sign) = ueb::CURRENCY.iter().find(|sign| sign.print == text) {
			self.sign(Kind::Symbol, sign, node.id, Part::Atom);
		} else if let Some(sign) = match text {
			sym::PARTIAL => Some(&ueb::PARTIAL),
			sym::NABLA => Some(&ueb::NABLA),
			sym::ANGLE => Some(&ueb::ANGLE),
			_ => None,
		} {
			self.sign(Kind::Symbol, sign, node.id, Part::Atom);
		} else if let Some(sign) = sign_for(ueb::SHAPES, text) {
			self.sign(Kind::Shape, sign, node.id, Part::Atom);
		} else if sym::is_shape(text) {
			let message =
				format!("UEB has no symbol for {text:?} but one that the transcriber makes up; it was left out");
			self.unsupported(node, message);
		} else if let Some((face, plain)) = single_char(text).and_then(faces::split)
			&& let Some(letter) = letters::letter_spelling(plain)
		{
			let kind = Kind::Letter { greek: letter.greek, capital: letter.capital };
			self.push(kind, vec![letter.cell], node.id, Part::Atom, "letter in a typeface");
			if let Some(token) = self.tokens.last_mut() {
				token.face = Some(face);
			}
			if face == Face::Fraktur {
				let message = "UEB has no indicator for Fraktur; the script one is written, as RUEB 9.2.1 writes ℜ, \
				               and it will be read as script";
				self.problems.push((DiagnosticCode::AmbiguousSymbol, node.id, message.to_string()));
			}
		} else if let Some(letter) = single_char(text).and_then(letters::letter_spelling) {
			let kind = Kind::Letter { greek: letter.greek, capital: letter.capital };
			let label = if letter.greek { "Greek letter" } else { "letter" };
			self.push(kind, vec![letter.cell], node.id, Part::Atom, label);
		} else {
			self.unsupported(node, format!("{text:?} is not a letter this crate can write in UEB; it was left out"));
		}
	}

	fn operator(&mut self, node: &Node, op: &str) {
		let id = node.id;
		let class = operator_class(op);
		if prime_count(op) > 0 {
			self.push(Kind::Prime, vec![ueb::PRIME; prime_count(op)], id, Part::Atom, "prime");
		} else if op == sym::PERCENT {
			self.sign(Kind::Percent, &ueb::PERCENT, id, Part::Atom);
		} else if class == OperatorClass::Postfix {
			self.push(Kind::Factorial, vec![ueb::FACTORIAL], id, Part::Atom, "factorial sign");
		} else if op == sym::BLANK {
			self.sign(Kind::Symbol, &ueb::BLANK_LINE, id, Part::Atom);
		} else if let Some(sign) = sign_for(PUNCTUATION, op).filter(|_| op == sym::QUESTION && !self.after_operand) {
			// GTM 3.6. It stands for something left out, and is spaced as that would be.
			self.sign(Kind::Symbol, sign, id, Part::Atom);
		} else if class == OperatorClass::Ellipsis {
			self.push(Kind::Ellipsis, vec![ueb::POINT; 3], id, Part::Atom, "ellipsis");
		} else if op == sym::CONTOUR_INTEGRAL {
			self.sign(Kind::Integral, &ueb::CONTOUR_INTEGRAL, id, Part::Atom);
		} else if let Some(sign) = sign_for(ueb::CIRCLED, op) {
			// It is ended as a shape is (GTM 14.3.1).
			self.sign(Kind::Shape, sign, id, Part::Atom);
		} else if sym::is_integral(op) {
			let count = match op {
				sym::DOUBLE_INTEGRAL => 2,
				sym::TRIPLE_INTEGRAL => 3,
				_ => 1,
			};
			if self.tokens.last().is_some_and(|t| t.kind == Kind::Integral && t.cells.first() == Some(&ueb::INTEGRAL)) {
				let message = "integral signs side by side will be read as a double or a triple one".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, id, message));
			}
			self.push(Kind::Integral, vec![ueb::INTEGRAL; count], id, Part::Atom, "integral sign");
		} else if let Some(braille) = large(op) {
			// GTM 7.9 writes a summation sign as the letter it looks like.
			self.push(Kind::Symbol, braille, id, Part::Atom, "large operator");
		} else if let Some(sign) = sign_for(ueb::QUOTES, op) {
			let kind = if class == OperatorClass::OpenQuote { Kind::OpenQuote } else { Kind::CloseQuote };
			self.sign(kind, sign, id, Part::Atom);
		} else if sym::is_dash(op) {
			// RUEB 7.2.4.
			let long = self.two_dashes && op == sym::EM_DASH;
			self.sign(Kind::Dash, &ueb::DASHES[usize::from(long)], id, Part::Atom);
		} else if op == sym::RATIO {
			// GTM 3.1.1: "it is best treated as an operation sign for purposes of spacing".
			self.push(Kind::Punctuation, vec![ueb::COLON], id, Part::Atom, "ratio sign");
		} else if let Some(sign) = sign_for(PUNCTUATION, op) {
			let mut before = self.tokens.iter().rev().filter(|t| t.kind != Kind::Space);
			let mut full_stop =
				|| before.next().is_some_and(|t| t.kind == Kind::Punctuation && t.cells == [ueb::POINT]);
			if op == sym::PERIOD && full_stop() && full_stop() {
				let message = "three full stops side by side will be read as an ellipsis".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, id, message));
			}
			self.sign(Kind::Punctuation, sign, id, Part::Atom);
			// RUEB 7.1.1 follows print, which the tree does not keep. A space is what tells a colon from a ratio sign.
			if self.baseline {
				self.space(id);
			}
		} else if class == OperatorClass::Separator {
			self.push(Kind::Comma, vec![ueb::COMMA], id, Part::Atom, "comma");
			if self.baseline {
				self.space(id);
			}
		} else if let Some(sign) = match op {
			sym::BAR => Some(&ueb::BAR),
			sym::SUCH_THAT => Some(&ueb::SUCH_THAT),
			_ => sign_for(SIGNS, sym::ordinary_length(op)),
		} {
			// With nothing before it, a tilde means "not".
			if class == OperatorClass::Prefix || (op == sym::TILDE && !self.after_operand) {
				self.sign(Kind::Symbol, sign, id, Part::Atom);
			} else if class != OperatorClass::Comparison {
				let spaced = self.after_unit && words::may_be_spaced(op);
				if spaced {
					self.space(id);
				}
				self.sign(Kind::Operation, sign, id, Part::Atom);
				if spaced {
					self.space(id);
				}
			} else if self.baseline {
				// GTM 3.1.1.
				self.space(id);
				self.sign(Kind::Comparison, sign, id, Part::Atom);
				self.space(id);
			} else {
				self.sign(Kind::Comparison, sign, id, Part::Atom);
			}
		} else if let Some(sign) = sign_for(BRACKETS, op) {
			let kind = match (class == OperatorClass::Open, op == sym::OPEN_ANGLE || op == sym::CLOSE_ANGLE) {
				(true, false) => Kind::OpenBracket,
				(false, false) => Kind::CloseBracket,
				(true, true) => Kind::OpenAngle,
				(false, true) => Kind::CloseAngle,
			};
			self.sign(kind, sign, id, Part::Atom);
		} else if let Some(parts) = modified::decompose(op) {
			self.compound(id, parts);
		} else if class != OperatorClass::Invisible {
			self.unsupported(node, format!("the sign {op:?} is not supported and was left out"));
		}
	}

	/// Writes a sign of comparison that UEB has no sign for as the sign it is made of, with what is under and over it.
	fn compound(&mut self, id: NodeId, (base, under, over): (&str, Option<&str>, Option<&str>)) {
		let ids = &mut NodeIds::default();
		let row = |ids: &mut NodeIds, sign: Option<&str>| {
			sign.map(|sign| {
				let kind = if sym::is_sign_identifier(sign) {
					NodeKind::Identifier(sign.to_string())
				} else {
					NodeKind::Operator(sign.to_string())
				};
				let item = Node { id: ids.fresh(), kind };
				Box::new(Node { id: ids.fresh(), kind: NodeKind::Row(vec![item]) })
			})
		};
		let base = Box::new(Node { id: ids.fresh(), kind: NodeKind::Operator(base.to_string()) });
		let (under, over) = (row(ids, under), row(ids, over));
		let node = Node { id: ids.fresh(), kind: NodeKind::Modified { base, under, over, open: None } };
		let (start, problems) = (self.tokens.len(), self.problems.len());
		self.modified(&node, false, 0);
		for token in &mut self.tokens[start..] {
			token.node = id;
			token.part = if token.part == Part::Atom { Part::Atom } else { Part::Extra };
		}
		for problem in &mut self.problems[problems..] {
			problem.1 = id;
		}
	}

	fn group(&mut self, node: &Node, open: &str, body: &Node, close: Option<&str>, height: usize) {
		let find = |print: &str| if print == sym::BAR { Some(&ueb::BAR) } else { sign_for(BRACKETS, print) };
		match find(open) {
			Some(sign) => {
				let kind = match open {
					sym::BAR => Kind::OpenBar,
					sym::OPEN_ANGLE => Kind::OpenAngle,
					_ => Kind::OpenBracket,
				};
				self.sign(kind, sign, node.id, Part::Open);
			}
			None => self.unsupported(node, format!("the delimiter {open:?} is not supported and was left out")),
		}
		self.followed(close.is_some(), |lin| lin.node(body, height + 1));
		self.incomplete |= close.is_none();
		let matching = match open {
			"(" => ")",
			"[" => "]",
			"{" => "}",
			sym::OPEN_ANGLE => sym::CLOSE_ANGLE,
			other => other,
		};
		let Some(close) = close.or((self.unclosed == Unclosed::Close).then_some(matching)) else { return };
		match find(close) {
			Some(sign) => {
				let kind = match close {
					sym::BAR => Kind::CloseBar,
					sym::CLOSE_ANGLE => Kind::CloseAngle,
					_ => Kind::CloseBracket,
				};
				self.sign(kind, sign, node.id, Part::Close);
			}
			None => self.unsupported(node, format!("the delimiter {close:?} is not supported and was left out")),
		}
	}

	fn grouped(&mut self, row: &Node, node: NodeId, slot: Slot, height: usize) {
		let label = "opening braille grouping indicator";
		self.push(Kind::Open, vec![ueb::GROUPING_OPEN], node, Part::Extra, label);
		self.followed(true, |lin| lin.node(row, height + 1));
		let label = "closing braille grouping indicator";
		self.push(Kind::Close, vec![ueb::GROUPING_CLOSE], node, Part::After(slot), label);
	}

	fn scripts(&mut self, node: &Node, base: &Node, scripts: [Option<&Node>; 2], open: Option<Slot>, height: usize) {
		let [sub, sup] = scripts;
		// A base that is several items, or that has scripts these would seem to belong with, is made one item with braille grouping indicators. The GTM does that for what a bar covers (12.1).
		let merges = match &base.kind {
			NodeKind::Row(items) => !items.is_empty(),
			NodeKind::Scripts { sup: None, .. } => true,
			NodeKind::Scripts { sup: Some(sup), .. } => sup.is_empty_row() || is_primes(sup) || is_degree(sup),
			// GTM 12.2. A prime is a sign and not an indicator, but after an indicator and its item it would seem to belong to that.
			NodeKind::Modified { under, over, .. } => {
				let marks = under.iter().chain(over).all(|row| modifiers::is_marks(row));
				sub.is_some() || !sup.is_some_and(is_primes) || !marks
			}
			_ => false,
		};
		if merges {
			self.grouped(base, node.id, Slot::Base, height);
		} else {
			self.followed(true, |lin| lin.node(base, height + 1));
		}
		// GTM 7.7: from bottom to top.
		if let Some(sub) = sub {
			// An open subscript has to be last, and a superscript cannot go before it here, so then it is closed.
			let closed = open != Some(Slot::Subscript) || sup.is_some();
			self.followed(sup.is_some(), |lin| lin.script(node.id, sub, Slot::Subscript, closed, height));
		}
		let Some(sup) = sup else { return };
		let closed = open != Some(Slot::Superscript);
		// RUEB 3.11: a degree sign is a sign, and not a superscript.
		if closed && is_degree(sup) {
			let ring = sup.row_items().and_then(<[Node]>::first).unwrap_or(sup);
			self.sign(Kind::Degree, &ueb::DEGREE, ring.id, Part::Atom);
			return;
		}
		// Primes are written straight after what they mark (GTM 11.5.1).
		let items = sup.row_items().unwrap_or_default();
		let primes = match leading_primes(items) {
			all if all == items.len() && !closed => 0,
			primes => primes,
		};
		items[..primes].iter().for_each(|prime| self.node(prime, height + 2));
		if primes == 0 {
			self.script(node.id, sup, Slot::Superscript, closed, height);
		} else if primes < items.len() {
			self.script_items(node.id, &items[primes..], Slot::Superscript, closed, height);
		}
	}

	fn script(&mut self, owner: NodeId, row: &Node, slot: Slot, closed: bool, height: usize) {
		self.script_items(owner, row.row_items().unwrap_or_default(), slot, closed, height);
	}

	/// Writes a level indicator and its item (GTM 7.1). An item that is not `closed` gets an opening grouping indicator and no closing one.
	fn script_items(&mut self, owner: NodeId, items: &[Node], slot: Slot, closed: bool, height: usize) {
		let (indicator, label) = level(slot);
		let kind = if indicator.len() > 1 { Kind::Place } else { Kind::Level };
		self.push(kind, indicator, owner, Part::Before(slot), label);
		let baseline = std::mem::replace(&mut self.baseline, false);
		match items {
			[] if closed => {
				self.incomplete = true;
				self.push(Kind::EmptyItem, Vec::new(), owner, Part::After(slot), "");
			}
			// While an item is being typed its opening sign alone makes it one, if there is nothing after it that it must be kept from.
			[item] if closed && (is_item(item) || (self.tail && begins_item(item))) => self.node(item, height + 2),
			_ => {
				let label = "opening braille grouping indicator";
				self.push(Kind::Open, vec![ueb::GROUPING_OPEN], owner, Part::Extra, label);
				self.followed(closed, |lin| lin.items(items, height + 2));
				if closed {
					let label = "closing braille grouping indicator";
					self.push(Kind::Close, vec![ueb::GROUPING_CLOSE], owner, Part::After(slot), label);
				}
			}
		}
		self.push(Kind::ItemEnd, Vec::new(), owner, Part::After(slot), "");
		self.baseline = baseline;
	}
}

/// The indicator for what goes in `slot`, and what it is called.
fn level(slot: Slot) -> (Vec<Cell>, &'static str) {
	match slot {
		Slot::Subscript => (vec![ueb::SUBSCRIPT], "subscript indicator"),
		Slot::Under => (cells(ueb::DIRECTLY_BELOW), "directly below indicator"),
		Slot::Over => (cells(ueb::DIRECTLY_ABOVE), "directly above indicator"),
		_ => (vec![ueb::SUPERSCRIPT], "superscript indicator"),
	}
}

/// The cells for a sum, a product, or another large operator that is not an integral sign: those of the letter or the sign of ordinary size.
fn large(op: &str) -> Option<Vec<Cell>> {
	let &(_, small) = sym::LARGE.iter().find(|(large, _)| *large == op)?;
	if let Some(sign) = sign_for(SIGNS, small) {
		return Some(cells(sign.braille));
	}
	let letter = single_char(small).and_then(letters::letter_spelling)?;
	Some(vec![ueb::CAPITAL, ueb::DOTS46, letter.cell])
}

/// The numeral that is all of `row`.
fn numeral(row: &Node) -> Option<(&Node, &str)> {
	match row.row_items()? {
		[node @ Node { kind: NodeKind::Number(text), .. }] if is_grouped_number(text) => Some((node, text)),
		_ => None,
	}
}

/// True if `node` is one item by the definition in GTM 7.1, so that a level indicator applies to all of it without grouping indicators.
fn is_item(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Number(text) => is_grouped_number(text),
		// Several letters are several symbols.
		NodeKind::Identifier(text) => !is_function_name(text),
		NodeKind::Text(text) => words::is_one_letter(text),
		// These are two signs or three.
		NodeKind::Operator(op) if matches!(op.as_str(), sym::DOUBLE_INTEGRAL | sym::TRIPLE_INTEGRAL) => false,
		NodeKind::Operator(op) if op == sym::RING => true,
		NodeKind::Operator(op) => matches!(
			operator_class(op),
			OperatorClass::Sign
				| OperatorClass::Operation
				| OperatorClass::Comparison
				| OperatorClass::Prefix
				| OperatorClass::Postfix
		),
		NodeKind::Fraction { denominator, closed, .. } => *closed && denominator.is_some(),
		NodeKind::Radical { closed, .. } => *closed,
		// "Matching pairs of round parentheses, square brackets or curly braces". Vertical bars are not in the list.
		NodeKind::Group { open, close, .. } => {
			matches!((open.as_str(), close.as_deref()), ("(", Some(")")) | ("[", Some("]")) | ("{", Some("}")))
		}
		NodeKind::Row(_) | NodeKind::Scripts { .. } | NodeKind::Modified { .. } | NodeKind::Unknown { .. } => false,
	}
}

/// True if `node` is the beginning of what would be one item.
fn begins_item(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Fraction { closed, .. } | NodeKind::Radical { closed, .. } => !closed,
		NodeKind::Group { open, close: None, .. } => matches!(open.as_str(), "(" | "[" | "{"),
		_ => false,
	}
}

/// What is needed to keep a token from being read as a contraction or a digit.
#[derive(Clone, Copy, Default)]
struct Need {
	/// How many symbols here need grade 1 mode (GTM 1.7.3). Two where only a word indicator will do.
	grade1: usize,
	/// A letter from a to j after a digit (RUEB 6.5.2). It takes its own indicator whatever mode is in effect, and is not counted.
	after_digit: bool,
}

fn emit(mut tokens: Vec<Token>, root: NodeId, options: &Options, writer: &mut Writer) {
	tidy(&mut tokens);
	spell_out(&mut tokens, options.ueb.grade1);
	lengthen_quotes(&mut tokens);
	terminate_shapes(&mut tokens);
	let needs = needs(&tokens);
	let capitals = capitals(&tokens);
	let (sequences, contracted): (Vec<&[Need]>, Vec<bool>) = {
		let mut sequences = Vec::new();
		let mut start = 0;
		for end in (0..=tokens.len()).filter(|&i| i == tokens.len() || tokens[i].kind == Kind::Space) {
			let contracted = tokens[start..end].iter().any(|t| matches!(t.kind, Kind::Contracted(_)));
			sequences.push((&needs[start..end], contracted));
			start = (end + 1).min(needs.len());
		}
		sequences.into_iter().unzip()
	};
	let count = |sequence: &[Need]| sequence.iter().map(|n| n.grade1).sum::<usize>();
	// GTM 1.7.3 (b).
	let passage = !options.ueb.grade1 && sequences.iter().filter(|s| count(s) > 0).count() >= 3;
	let encoding = options.ueb.output;
	let write = |writer: &mut Writer, cells: &[Cell], node: NodeId, part: Part, label: &'static str| {
		let text: String = cells.iter().map(|&cell| encoding.encode(cell)).collect();
		writer.push(&text, node, part, label);
	};
	// RUEB 7.6.9: the opening quotation mark goes before a grade 1 indicator, and would be read as a question mark after it.
	let mut begins_passage = passage;
	let mut sequence = 0;
	let mut begins = true;
	// Grade 1 mode is in effect for the rest of the symbols-sequence.
	let mut word = false;
	// Its indicator has still to be written.
	let mut begins_word = false;
	for (i, token) in tokens.iter().enumerate() {
		if begins {
			// GTM 1.7.5 (a) keeps the contracted words of a symbols-sequence and puts a symbol indicator before each sign that needs one, where a word indicator would have them spelled out.
			let symbols = contracted[sequence] && sequences[sequence].iter().all(|n| n.grade1 <= 1);
			word = !passage && !options.ueb.grade1 && count(sequences[sequence]) > 1 && !symbols;
			begins_word = word;
			begins = false;
		}
		if token.kind != Kind::OpenQuote || needs[i].grade1 > 0 {
			if std::mem::take(&mut begins_passage) {
				write(writer, &[ueb::GRADE1; 3], root, Part::Extra, "grade 1 passage indicator");
			}
			if std::mem::take(&mut begins_word) {
				write(writer, &[ueb::GRADE1; 2], root, Part::Extra, "grade 1 word indicator");
			}
		}
		let grade1 = passage || options.ueb.grade1 || word;
		if let Some(face) = token.face {
			let (braille, label) = ueb::typeform(face);
			write(writer, &cells(braille), token.node, Part::Extra, label);
		}
		if needs[i].after_digit || (needs[i].grade1 > 0 && !grade1) {
			write(writer, &[ueb::GRADE1], token.node, Part::Extra, "grade 1 symbol indicator");
		}
		if let (Kind::Contracted(letters), Part::Char(at), true) = (token.kind, token.part, grade1) {
			for (k, letter) in letters.bytes().enumerate() {
				write(writer, &[Cell::ascii(letter)], token.node, Part::Char(at + k as u32), token.label);
			}
			continue;
		}
		let mut cells = token.cells.clone();
		match token.kind {
			Kind::Space => {
				begins = true;
				sequence += 1;
			}
			Kind::Letter { greek, .. } => {
				if greek {
					cells.insert(0, ueb::DOTS46);
				}
				cells.splice(0..0, std::iter::repeat_n(ueb::CAPITAL, capitals[i]));
			}
			Kind::EmptyItem if tokens[i + 1..].iter().any(|t| !t.cells.is_empty()) => {
				cells = vec![ueb::GROUPING_OPEN, ueb::GROUPING_CLOSE];
			}
			_ => {}
		}
		write(writer, &cells, token.node, token.part, token.label);
	}
	if passage {
		write(writer, &[ueb::GRADE1, ueb::TERMINATOR], root, Part::Extra, "grade 1 terminator");
	}
}

/// Spells out the contracted words that may not be contracted where they are: all of them in grade 1 mode, and elsewhere those whose contraction is used only where the word stands alone (RUEB 2.6) or a space comes after it, where that is not so. Those that have another form for there are written in it instead.
fn spell_out(tokens: &mut Vec<Token>, grade1: bool) {
	let contracted = |t: &Token| matches!(t.kind, Kind::Contracted(_));
	let mut i = 0;
	while i < tokens.len() {
		if !contracted(&tokens[i]) {
			i += 1;
			continue;
		}
		let end = i + tokens[i..].iter().take_while(|t| contracted(t)).count();
		let word: String = tokens[i..end]
			.iter()
			.filter_map(|t| if let Kind::Contracted(l) = t.kind { Some(l) } else { None })
			.collect();
		let before = tokens[..i].iter().rev().map(|t| t.kind).find(|&k| k != Kind::ItemEnd);
		let after = tokens[end..].iter().map(|t| t.kind).take_while(|&k| k != Kind::Space);
		let alone_after = after.clone().all(may_follow_alone);
		let alone_before = before.is_none_or(|k| matches!(k, Kind::Space | Kind::OpenBracket | Kind::OpenQuote));
		let fits = match contractions::place(&word) {
			Place::Anywhere => true,
			Place::Alone => alone_before && alone_after,
			Place::BeforeSpace => alone_after,
		};
		if !grade1 && fits {
			i = end;
			continue;
		}
		let (node, label, Part::Char(start)) = (tokens[i].node, tokens[i].label, tokens[i].part) else {
			unreachable!()
		};
		if !grade1 && let Some(form) = contractions::inside(&word) {
			let mut at = start;
			let pieces: Vec<Token> = contractions::pieces(form)
				.map(|piece| {
					let token = Token {
						kind: Kind::Contracted(piece.letters),
						cells: cells(piece.braille),
						node,
						part: Part::Char(at),
						label,
						face: None,
					};
					at += piece.letters.len() as u32;
					token
				})
				.collect();
			let count = pieces.len();
			tokens.splice(i..end, pieces);
			i += count;
			continue;
		}
		let letters: Vec<Token> = tokens[i..end]
			.iter()
			.flat_map(|t| {
				let (Kind::Contracted(letters), Part::Char(at)) = (t.kind, t.part) else { unreachable!() };
				letters.bytes().enumerate().map(move |(k, letter)| Token {
					kind: Kind::Letter { greek: false, capital: false },
					cells: vec![Cell::ascii(letter)],
					node: t.node,
					part: Part::Char(at + k as u32),
					label: t.label,
					face: None,
				})
			})
			.collect();
		let count = letters.len();
		tokens.splice(i..end, letters);
		i += count;
	}
}

/// Takes out the spaces that separate nothing.
fn tidy(tokens: &mut Vec<Token>) {
	let mut kept: Vec<Token> = Vec::with_capacity(tokens.len());
	for token in tokens.drain(..) {
		let last = kept.iter().rev().map(|t| t.kind).find(|&k| k != Kind::ItemEnd);
		if token.kind == Kind::Space && last.is_none_or(|k| k == Kind::Space || k.opens()) {
			continue;
		}
		let spaced = kept.last().is_some_and(|t| t.kind == Kind::Space);
		// The space after a mark of punctuation comes after the last of several.
		let mark = |t: &Token| matches!(t.kind, Kind::Punctuation | Kind::Comma);
		// A time of day (GTM 2.4).
		let time = token.kind == Kind::NumericIndicator
			&& kept.len() > 2
			&& kept[kept.len() - 2].cells == [ueb::COLON]
			&& kept[kept.len() - 3].kind == Kind::Digit;
		let sequence = matches!(token.kind, Kind::Punctuation | Kind::Comma)
			&& kept.iter().rev().nth(1).is_some_and(mark)
			&& (token.kind == Kind::Punctuation
				|| kept.iter().rev().nth(1).is_some_and(|t| t.kind == Kind::Punctuation));
		// Print does not usually space a dash from a mark (RUEB 7.5.4).
		let dash = token.kind == Kind::Dash && kept.iter().rev().nth(1).is_some_and(mark);
		if spaced && (token.kind.closes() || sequence || time || dash) {
			kept.pop();
		}
		kept.push(token);
	}
	if kept.last().is_some_and(|t| t.kind == Kind::Space) {
		kept.pop();
	}
	*tokens = kept;
}

/// Ends each shape that has something other than a space after it (GTM 14.1.2).
fn terminate_shapes(tokens: &mut [Token]) {
	let mut followed = false;
	let mut last = true;
	for token in tokens.iter_mut().rev() {
		match token.kind {
			Kind::ItemEnd => continue,
			// It is written if anything comes after it at all.
			Kind::EmptyItem => {
				followed = !last;
				continue;
			}
			Kind::Shape if followed => token.cells.push(ueb::SHAPE_TERMINATOR),
			_ => {}
		}
		followed = token.kind != Kind::Space;
		last = false;
	}
}

/// Writes quotation marks with two cells where one would be read as a question mark (RUEB 7.6.7) or as a word (7.6.8), and those that go with them.
fn lengthen_quotes(tokens: &mut [Token]) {
	let quote = |token: &Token| {
		matches!(token.kind, Kind::OpenQuote | Kind::CloseQuote)
			&& (token.cells == [ueb::QUOTE] || token.cells == cells("0"))
	};
	// For each token, whether nothing but closing signs comes between it and the next space.
	let mut ends = vec![true; tokens.len() + 1];
	for (i, token) in tokens.iter().enumerate().rev() {
		ends[i] = match token.kind {
			Kind::Space | Kind::Hyphen | Kind::Dash => true,
			kind => ends[i + 1] && may_follow_alone(kind),
		};
	}
	let mut open = Vec::new();
	let mut begins = true;
	for i in 0..tokens.len() {
		let kind = tokens[i].kind;
		if quote(&tokens[i]) {
			let alone = begins && ends[i + 1];
			if kind == Kind::OpenQuote {
				open.push(i);
				if alone || !begins {
					lengthen(&mut tokens[i]);
				}
			} else {
				let partner: Option<usize> = open.pop();
				if alone && let Some(at) = partner {
					lengthen(&mut tokens[at]);
				}
				if alone || partner.is_some_and(|at| tokens[at].cells.len() > 1) {
					lengthen(&mut tokens[i]);
				}
			}
		}
		begins = match kind {
			Kind::Space | Kind::Hyphen | Kind::Dash => true,
			Kind::OpenBracket | Kind::OpenQuote => begins,
			_ => false,
		};
	}
}

fn lengthen(token: &mut Token) {
	if token.cells.len() == 1 {
		token.cells.insert(0, ueb::TWO_CELL);
		token.label = if token.kind == Kind::OpenQuote {
			"two-cell opening quotation mark"
		} else {
			"two-cell closing quotation mark"
		};
	}
}

/// What can come between something that stands alone and the space after it (RUEB 2.6.3).
fn may_follow_alone(kind: Kind) -> bool {
	matches!(
		kind,
		Kind::Comma
			| Kind::Punctuation
			| Kind::CloseBracket
			| Kind::CloseQuote
			| Kind::Factorial
			| Kind::Ellipsis
			| Kind::ItemEnd
	)
}

/// How many capitals indicators go before each token.
fn capitals(tokens: &[Token]) -> Vec<usize> {
	let capital = |i: usize| matches!(tokens.get(i).map(|t| t.kind), Some(Kind::Letter { capital: true, .. }));
	let mut counts = vec![0; tokens.len()];
	let mut i = 0;
	while i < tokens.len() {
		let start = i;
		// Each letter in a typeface has its own indicators.
		while capital(i) && (i == start || (tokens[i].face.is_none() && tokens[start].face.is_none())) {
			counts[i] = 1;
			i += 1;
		}
		// RUEB 8.4: one capitalised word indicator for several capitals, unless lower-case letters come next, which it would also cover. With a script on the last of them, GTM 16.2 writes each with its own (`,c,h5#d`).
		let next = tokens.get(i).map(|t| t.kind);
		if i > start + 1
			&& !matches!(
				next,
				Some(Kind::Letter { .. } | Kind::Function(_) | Kind::Level | Kind::Place | Kind::Mark | Kind::Prime)
			) {
			counts[start..i].fill(0);
			counts[start] = 2;
		}
		i = i.max(start + 1);
	}
	counts
}

/// Finds what needs a grade 1 indicator when the text around it is contracted.
fn needs(tokens: &[Token]) -> Vec<Need> {
	let mut needs = vec![Need::default(); tokens.len()];
	// The last token that writes something, before the current one and in its symbols-sequence.
	let mut previous: Option<usize> = None;
	// The numeric indicator sets grade 1 mode for the rest of the symbols-sequence (RUEB 6.5.1).
	let mut numeric = false;
	// Nothing but opening brackets yet (RUEB 2.6.2).
	let mut only_brackets = true;
	// A letter here is part of a run already looked at.
	let mut in_run = 0;
	for (i, token) in tokens.iter().enumerate() {
		let before = previous.map(|j| tokens[j].kind);
		let first_cell = match token.kind {
			Kind::Letter { greek: false, capital: false } | Kind::Function(_) => token.cells.first(),
			_ => None,
		};
		if first_cell.is_some_and(|&cell| ueb::cell_digit(cell).is_some()) {
			let after_comma = before == Some(Kind::Comma)
				&& previous
					.and_then(|j| tokens[..j].iter().rev().find(|t| !t.cells.is_empty()))
					.is_some_and(|t| t.kind == Kind::Digit);
			needs[i].after_digit = before == Some(Kind::Digit) || after_comma;
		}
		// RUEB 6.5.2 names the full stop too.
		let after_point =
			before == Some(Kind::Punctuation) && numeric && previous.is_some_and(|j| tokens[j].cells == [ueb::POINT]);
		if after_point && first_cell.is_some_and(|&cell| ueb::cell_digit(cell).is_some()) {
			needs[i].after_digit = true;
		}
		let after_letter = matches!(before, Some(k) if k.is_latin_letter() || matches!(k, Kind::Function(_)));
		// Between two letters these are the groupsigns `ff` and `ea`.
		let between_letters = || {
			after_letter
				&& matches!(
					tokens[i + 1..].iter().map(|t| t.kind).find(|&k| k != Kind::ItemEnd),
					Some(Kind::Letter { greek: false, capital: false } | Kind::Function(_))
				)
		};
		let grade1 = match token.kind {
			_ if numeric => 0,
			Kind::Open | Kind::Close | Kind::Level => 1,
			// GTM 11.3. The closed integral sign begins with a prefix, and is no contraction.
			Kind::Integral => token.cells.iter().take_while(|&&c| c == ueb::INTEGRAL).count(),
			Kind::Mark => usize::from(ueb::is_contraction(&token.cells)),
			// GTM 13.1.
			Kind::Comparison if token.cells.first() == Some(&ueb::ARROW) => 1,
			// GTM 11.3.
			Kind::Comparison if token.cells == cells(ueb::THEREFORE) => 1,
			// GTM 11.3. A double prime is one symbol (RUEB 3.15), and a triple prime is written as a double and a single one.
			Kind::Prime if before != Some(Kind::Prime) => {
				let run = tokens[i..].iter().take_while(|t| t.kind == Kind::Prime);
				run.map(|t| t.cells.len()).sum::<usize>().div_ceil(2)
			}
			Kind::Letter { greek: true, capital: false } => {
				usize::from(after_letter && token.cells.first().is_some_and(|&c| ueb::is_final_groupsign(c)))
			}
			Kind::Factorial | Kind::Comma => usize::from(between_letters()),
			// GTM 14.1. The indicator of a filled shape is no contraction.
			Kind::Shape => usize::from(token.cells.first() == Some(&ueb::SHAPE)),
			// RUEB 7.5.2 to 7.5.4: a question mark for something left out.
			Kind::Symbol if token.cells == cells("8") => usize::from(only_brackets),
			// RUEB 7.1.3 and 7.5.
			Kind::Punctuation => {
				let cell = token.cells.first().map(|c| c.to_ascii());
				let next = tokens[i + 1..].iter().map(|t| t.kind).find(|&k| k != Kind::ItemEnd);
				let alone = next.is_none_or(|k| k == Kind::Space);
				usize::from(if only_brackets {
					!alone || matches!(cell, Some('2' | '8'))
				} else {
					matches!(cell, Some('2' | '3')) && between_letters()
				})
			}
			Kind::Letter { greek: false, .. } if i >= in_run => {
				let run: Vec<&Token> = tokens[i..]
					.iter()
					.enumerate()
					.take_while(|&(k, t)| {
						t.kind.is_latin_letter() && (k == 0 || (t.face.is_none() && token.face.is_none()))
					})
					.map(|(_, t)| t)
					.collect();
				in_run = i + run.len();
				// RUEB 2.6.3.
				let alone = only_brackets
					&& tokens[in_run..]
						.iter()
						.map(|t| t.kind)
						.take_while(|&k| !matches!(k, Kind::Space | Kind::Hyphen | Kind::Dash))
						.all(may_follow_alone);
				let letters =
					|| run.iter().flat_map(|t| &t.cells).map(|c| c.to_ascii().to_ascii_lowercase()).collect::<String>();
				// In mathematics letters side by side are never contracted (GTM 1.6), but a word that is spelled out could have been. Letters that are pronounced one by one could not (RUEB 10.12.1).
				let initials =
					run.len() > 1 && run.iter().all(|t| matches!(t.kind, Kind::Letter { capital: true, .. }));
				if matches!(token.part, Part::Char(_)) && run.len() > 1 && !initials {
					let mark = tokens.get(in_run).is_some_and(|t| matches!(t.kind, Kind::Comma | Kind::Punctuation));
					if words::could_be_contracted(&letters(), mark) {
						needs[i].grade1 = 2;
					}
				}
				match alone.then(|| misreading(&letters())) {
					_ if needs[i].grade1 > 0 => 2,
					Some(Misreading::AtStart) => 1,
					Some(Misreading::Inside) => 2,
					_ => 0,
				}
			}
			// RUEB 7.6.10.
			Kind::OpenQuote | Kind::CloseQuote if only_brackets && token.cells.first() == Some(&ueb::CAPITAL) => {
				let after = tokens[i + 1..].iter().map(|t| t.kind);
				let alone =
					after.take_while(|&k| !matches!(k, Kind::Space | Kind::Hyphen | Kind::Dash)).all(may_follow_alone);
				usize::from(alone)
			}
			_ => 0,
		};
		needs[i].grade1 = grade1;
		match token.kind {
			Kind::Space => {
				previous = None;
				numeric = false;
				only_brackets = true;
				continue;
			}
			Kind::NumericIndicator => numeric = true,
			// RUEB 2.6.1 and 5.6.2.
			Kind::Hyphen | Kind::Dash => {
				previous = None;
				numeric = false;
				only_brackets = true;
				continue;
			}
			_ => {}
		}
		only_brackets &= matches!(token.kind, Kind::OpenBracket | Kind::OpenQuote);
		if !token.cells.is_empty() {
			previous = Some(i);
		}
	}
	needs
}
