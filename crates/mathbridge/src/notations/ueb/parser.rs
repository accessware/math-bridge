//! UEB to tree.
//!
//! UEB brackets what it encloses: a fraction has an opening and a closing indicator, and what a level indicator applies to is the next item, which is one symbol unless something encloses more. So this is a recursive-descent parser, unlike the one for Nemeth.
//!
//! # Grade 1 mode
//!
//! Most of the indicators are contractions too. The superscript indicator is the groupsign `in`, and which it is depends on whether grade 1 mode is in effect (RUEB 5.1). This crate reads mathematics only, so it always takes the mathematical reading. But it keeps track of the mode, and where the braille lacks the grade 1 indicator it should have, a diagnostic says so. GTM 1.7.8 describes just that kind of braille: "technically incorrect", but with a clear meaning. An indicator that is not needed is correct (RUEB 5.10) and passes without comment.
//!
//! Numeric mode is different: there the letters a to j are digits, and the parser has to know (RUEB 6).
//!
//! # Closing signs
//!
//! [`Parser::row`] reads items until a closing sign for something that is open, and leaves that sign for whoever opened it. If it belongs to something further out, what is inside stays unclosed in the tree. A closing sign with nothing to close is kept as a sign, or as unknown braille, and reported.

mod modifiers;
mod words;

use std::collections::HashSet;

use super::symbols::{
	self as ueb, BAR, BRACKETS, DASHES, EMPTY_SET, INFINITY, MARKS_OVER, MARKS_UNDER, Misreading, PUNCTUATION, QUOTES,
	SIGNS, Sign, is_prefix, misreading,
};
use crate::{
	Notation, Options, Parsed,
	bars::{could_pair_otherwise, ends_operand, is_function_base, may_open, settle, such_that_is_due},
	braille::{BrailleEncoding, Cell},
	diag::{Diagnostic, DiagnosticCode},
	double_bars::join,
	faces::{self, Face},
	letters::{self, cell_greek, cell_letter},
	map::Part,
	sink::Sink,
	symbols::{
		self as sym, FUNCTION_NAMES, OperatorClass, is_function_name, is_grouped_number, is_numeral_start, is_primes,
		leading_primes, operator_class, single_char,
	},
	text::Span,
	tree::{Node, NodeId, NodeKind, Slot},
	words::ends_in_text,
};

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let encoding = options.ueb.input.unwrap_or_else(|| BrailleEncoding::detect(input));
	let cells = input
		.char_indices()
		.map(|(start, ch)| {
			let cell = if ch.is_ascii_whitespace() { Some(Cell::BLANK) } else { encoding.decode(ch) };
			(cell, Span::new(start, start + ch.len_utf8()))
		})
		.collect();
	let mut sink = Sink::new(input, Notation::Ueb, &options.limits);
	let root = sink.fresh();
	let mut parser = Parser {
		text: input,
		cells,
		sink,
		pos: 0,
		open: Vec::new(),
		always_grade1: options.ueb.grade1,
		passage: None,
		word: false,
		numeric: false,
		symbol: false,
		capitals: Capitals::Off,
		only_brackets: true,
		letter_end: None,
		sealed: None,
		placed: None,
		seen_word: false,
		scripts: 0,
		alone_until: None,
		ratios: Vec::new(),
		angles: HashSet::new(),
	};
	parser.angles = parser.pair_angles();
	let items = parser.row(root, 0);
	debug_assert!(parser.pos >= parser.cells.len(), "only the end of the input ends the outermost row");
	if let Some(span) = parser.passage {
		let message = "the grade 1 passage begun here has not been terminated";
		parser.sink.diag(DiagnosticCode::UnclosedDelimiter, span, message);
	}
	let mut tree = parser.sink.node_with(root, NodeKind::Row(items), Span::new(0, input.len()));
	join(&mut tree, &mut parser.sink, 2);
	parser.sink.finish(tree)
}

/// Something that is open, and so can be closed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Open {
	Numerator,
	Denominator,
	Radical,
	/// The grouping indicators around a base.
	Grouping,
	/// The grouping indicators around a script.
	Script,
	Bracket,
	/// An angle bracket, whose signs are those of less-than and greater-than (GTM 5).
	Angle,
	Bar,
}

/// A closing sign, or the fraction line, which closes a numerator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Close {
	FractionLine,
	Fraction,
	Radical,
	Grouping,
	Bracket(&'static Sign),
	Bar,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Capitals {
	Off,
	/// Until something that is not a letter (RUEB 8.4.2).
	Word,
	/// Until the capitals terminator (RUEB 8.5.3).
	Passage,
}

struct Parser<'a> {
	text: &'a str,
	cells: Vec<(Option<Cell>, Span)>,
	sink: Sink<'a>,
	pos: usize,
	open: Vec<Open>,
	/// The whole text is in grade 1.
	always_grade1: bool,
	/// Grade 1 mode as set by a passage indicator, which was here.
	passage: Option<Span>,
	/// As set by a word indicator.
	word: bool,
	/// As set by a numeric indicator.
	numeric: bool,
	/// As set by a symbol indicator, for the symbol at `pos`.
	symbol: bool,
	capitals: Capitals,
	/// Nothing but opening brackets since the last space (RUEB 2.6.2).
	only_brackets: bool,
	/// Where the last Latin letter read ended.
	letter_end: Option<usize>,
	/// The last item read that was in grouping indicators of its own: what follows applies to all of it.
	sealed: Option<NodeId>,
	/// The last item read with something over or under it that came after an indicator, as a script does, and which of the two it was.
	placed: Option<(NodeId, Slot)>,
	/// A word has been read that could be nothing else.
	seen_word: bool,
	/// How many scripts and indexes what is being read is in. There signs of comparison have no spaces (GTM 3.1.3).
	scripts: usize,
	/// What was last found about a quotation mark that begins a word: whether it stands alone, which holds up to here.
	alone_until: Option<(usize, bool)>,
	/// What to report about the ratio signs in the rows being read, which may be colons.
	ratios: Vec<Diagnostic>,
	/// Where the signs of less-than are that open an angle bracket. See [`Parser::pair_angles`].
	angles: HashSet<usize>,
}

impl Parser<'_> {
	fn cell(&self, i: usize) -> Option<Cell> {
		self.cells.get(i).and_then(|c| c.0)
	}

	fn at(&self, i: usize, cell: Cell) -> bool {
		self.cell(i) == Some(cell)
	}

	/// The source text of the cells from `from` up to `to`.
	fn span(&self, from: usize, to: usize) -> Span {
		let end = self.cells.last().map_or(0, |c| c.1.end);
		let start = self.cells.get(from).map_or(end, |c| c.1.start);
		let end = if to > from { self.cells.get(to - 1).map_or(end, |c| c.1.end) } else { start };
		Span::new(start, end)
	}

	fn here(&self) -> usize {
		self.span(self.pos, self.pos).start
	}

	/// Claims the next `count` cells for `node`.
	fn take(&mut self, count: usize, node: NodeId, part: Part, label: &'static str) -> Span {
		let to = (self.pos + count).min(self.cells.len());
		let span = self.span(self.pos, to);
		self.sink.seg(span, node, part, label);
		self.pos = to;
		span
	}

	fn matches(&self, i: usize, braille: &str) -> bool {
		braille.chars().enumerate().all(|(k, c)| self.cell(i + k).is_some_and(|cell| Some(cell) == Cell::from_ascii(c)))
	}

	fn sign_at(&self, i: usize, table: &'static [Sign]) -> Option<&'static Sign> {
		table.iter().find(|sign| self.matches(i, sign.braille))
	}

	/// The end of the run of letter cells that begins at `i`.
	fn letters_end(&self, mut i: usize) -> usize {
		while self.cell(i).and_then(cell_letter).is_some() {
			i += 1;
		}
		i
	}

	fn letters_at(&self, from: usize, to: usize) -> String {
		(from..to).filter_map(|i| self.cell(i).and_then(cell_letter)).collect()
	}

	fn in_grade1(&self) -> bool {
		self.always_grade1 || self.passage.is_some() || self.word || self.numeric || self.symbol
	}

	/// Notes that the symbol at `pos` is being read, and says whether grade 1 mode is in effect for it.
	fn begin_symbol(&mut self) -> bool {
		let grade1 = self.in_grade1();
		self.symbol = false;
		self.only_brackets = false;
		grade1
	}

	/// True if the cell at `pos` has a Latin letter right before and right after it. Only there can it be one of the groupsigns `ea`, `ff`, and `gg` (RUEB 10.6.5).
	fn between_letters(&self) -> bool {
		self.letter_end == Some(self.pos) && self.cell(self.pos + 1).and_then(cell_letter).is_some()
	}

	/// Reports a symbol read outside grade 1 mode that is also a contraction.
	fn needs_grade1(&mut self, grade1: bool, span: Span, what: &str, contraction: &str) {
		if !grade1 {
			let message = format!(
				"read as {what}, but without a grade 1 indicator these cells are the contraction {contraction:?} (RUEB 5.1)"
			);
			self.sink.diag(DiagnosticCode::MissingIndicator, span, message);
		}
	}

	/// RUEB 8.4.2: anything but a letter ends the effect of a capitalised word indicator.
	fn settle_capitals(&mut self) {
		let letter = self.cell(self.pos).is_some_and(|c| cell_letter(c).is_some() || c == ueb::CAPITAL)
			|| (self.at(self.pos, ueb::DOTS46) && self.cell(self.pos + 1).and_then(|c| cell_greek(c, true)).is_some());
		if self.capitals == Capitals::Word && !letter {
			self.capitals = Capitals::Off;
		}
	}

	/// Keeps the next `count` cells as a node that stands for itself only.
	fn unknown(&mut self, count: usize, code: DiagnosticCode, message: String) -> Node {
		let id = self.sink.fresh();
		let span = self.take(count, id, Part::Atom, "unknown braille");
		let text = self.text.get(span.start..span.end).unwrap_or_default().to_string();
		self.sink.diag_full(Diagnostic::new(code, span, message).with_node(id));
		self.sink.node_with(id, NodeKind::Unknown { notation: Notation::Ueb, text }, span)
	}

	fn operator(&mut self, count: usize, print: &str, label: &'static str) -> Node {
		let id = self.sink.fresh();
		let span = self.take(count, id, Part::Atom, label);
		self.sink.node_with(id, NodeKind::Operator(print.to_string()), span)
	}

	/// Reads the indicators that stand for nothing themselves: those that set or end grade 1 mode and those that end capitals mode.
	fn indicators(&mut self, owner: NodeId) {
		loop {
			if self.at(self.pos, ueb::CAPITAL) && self.at(self.pos + 1, ueb::TERMINATOR) {
				let span = self.take(2, owner, Part::Extra, "capitals terminator");
				if self.capitals == Capitals::Off {
					let message = "a capitals terminator with no capitals mode to end";
					self.sink.diag(DiagnosticCode::MisplacedIndicator, span, message);
				}
				self.capitals = Capitals::Off;
				continue;
			}
			if !self.at(self.pos, ueb::GRADE1) {
				return;
			}
			if self.at(self.pos + 1, ueb::TERMINATOR) {
				let span = self.take(2, owner, Part::Extra, "grade 1 terminator");
				if self.passage.is_none() && !self.word && !self.numeric {
					let message = "a grade 1 terminator with no grade 1 mode to end";
					self.sink.diag(DiagnosticCode::MisplacedIndicator, span, message);
				}
				(self.passage, self.word, self.numeric, self.symbol) = (None, false, false, false);
				continue;
			}
			let count = (0..3).take_while(|&k| self.at(self.pos + k, ueb::GRADE1)).count();
			let span = match count {
				3 => {
					let span = self.take(3, owner, Part::Extra, "grade 1 passage indicator");
					self.passage = Some(span);
					span
				}
				2 => {
					self.word = true;
					self.take(2, owner, Part::Extra, "grade 1 word indicator")
				}
				_ => {
					self.symbol = true;
					self.take(1, owner, Part::Extra, "grade 1 symbol indicator")
				}
			};
			if self.pos >= self.cells.len() {
				let message = "a grade 1 indicator with nothing after it yet";
				self.sink.diag(DiagnosticCode::PartialToken, span, message);
			} else if self.at(self.pos, Cell::BLANK) && count < 3 {
				self.symbol = false;
				let message = "a grade 1 indicator before a space applies to nothing";
				self.sink.diag(DiagnosticCode::MisplacedIndicator, span, message);
			}
		}
	}

	fn close_at(&self, i: usize) -> Option<(Close, usize)> {
		let cell = self.cell(i)?;
		if cell == ueb::FRACTION_CLOSE {
			Some((Close::Fraction, 1))
		} else if cell == ueb::RADICAL_CLOSE {
			Some((Close::Radical, 1))
		} else if cell == ueb::GROUPING_CLOSE {
			Some((Close::Grouping, 1))
		} else if self.matches(i, "./") {
			Some((Close::FractionLine, 2))
		} else if self.matches(i, BAR.braille) {
			Some((Close::Bar, 2))
		} else {
			let sign = self.sign_at(i, BRACKETS).filter(|s| sym::is_close_delimiter(s.print))?;
			// The closing angle bracket is the greater-than sign, which closes only an angle bracket, and only with no space before it.
			if sign.print == sym::CLOSE_ANGLE && !(self.open.contains(&Open::Angle) && self.angle_closes(i)) {
				return None;
			}
			Some((Close::Bracket(sign), 2))
		}
	}

	/// True if the sign at `i` is that of a closing angle bracket, and not the start of a longer sign such as `≯` or `≧`, and has no space before it, as a bracket does and the greater-than sign, outside scripts, does not.
	fn angle_closes(&self, i: usize) -> bool {
		self.sign_at(i, SIGNS).is_some_and(|sign| sign.print == sym::GREATER)
			&& !self.marked(i + 2)
			&& i > 0
			&& !self.at(i - 1, Cell::BLANK)
	}

	/// True if what is under or over the sign before it begins at `i`: a mark, as in `≲`, which is less-than with a tilde under it, or the indicator for something directly under or over it, as in `≦`.
	fn marked(&self, i: usize) -> bool {
		MARKS_OVER.iter().chain(MARKS_UNDER).any(|mark| self.matches(i, mark.braille))
			|| self.matches(i, ueb::DIRECTLY_BELOW)
			|| self.matches(i, ueb::DIRECTLY_ABOVE)
	}

	/// True if the sign at `i`, which is that of the opening angle bracket and of less-than, opens an angle bracket.
	fn angle_opens(&self, i: usize) -> bool {
		self.angles.contains(&i)
	}

	/// Finds the signs of less-than that open an angle bracket: something follows each with no space between, and a closing one, which has no space before it, pairs with it later as brackets pair. The others are less-than. GTM 5 has the signs; GTM 3.1 spaces signs of comparison, as brackets are not. This is one pass over the input, so that each sign does not look to the end of it.
	fn pair_angles(&self) -> HashSet<usize> {
		let (mut open, mut paired) = (Vec::new(), HashSet::new());
		let mut k = 0;
		while k < self.cells.len() {
			// Whole signs, so that the start of `≮` or `≯` is not taken for a bracket.
			let Some(sign) = self.sign_at(k, SIGNS) else {
				k += 1;
				continue;
			};
			if sign.print == sym::LESS && !(self.at(k + 2, Cell::BLANK) || self.ends_at(k + 2) || self.marked(k + 2)) {
				open.push(k);
			} else if sign.print == sym::GREATER
				&& self.angle_closes(k)
				&& let Some(at) = open.pop()
			{
				paired.insert(at);
			}
			k += sign.braille.len();
		}
		paired
	}

	/// Whether `close` ends the row of `items` being read, because it closes what that row is in or something further out.
	fn ends_row(&self, close: Close, items: &[Node]) -> bool {
		let is_open = |open: Open| self.open.contains(&open);
		match close {
			Close::FractionLine => {
				// A line closes the innermost fraction's numerator, and nothing if that fraction has its line already.
				let fraction = self.open.iter().rev().find(|o| matches!(o, Open::Numerator | Open::Denominator));
				fraction == Some(&Open::Numerator)
			}
			Close::Fraction => is_open(Open::Numerator) || is_open(Open::Denominator),
			Close::Radical => is_open(Open::Radical),
			Close::Grouping => is_open(Open::Grouping) || is_open(Open::Script),
			Close::Bracket(_) => is_open(Open::Bracket) || is_open(Open::Angle),
			Close::Bar => self.open.last() == Some(&Open::Bar) && ends_operand(items),
		}
	}

	/// Reads items up to the end, or up to a closing sign for something that is open.
	fn row(&mut self, owner: NodeId, depth: usize) -> Vec<Node> {
		let mut items: Vec<Node> = Vec::new();
		// Spaces since the last item, if they may mean something.
		let mut space: Option<Span> = None;
		let mut after_space = false;
		let ratios = self.ratios.len();
		self.sealed = None;
		loop {
			self.indicators(owner);
			if self.pos >= self.cells.len() {
				break;
			}
			self.settle_capitals();
			if self.at(self.pos, Cell::BLANK) {
				let count = (self.pos..self.cells.len()).take_while(|&i| self.at(i, Cell::BLANK)).count();
				let span = self.take(count, owner, Part::Extra, "space");
				(self.word, self.numeric, self.only_brackets) = (false, false, true);
				after_space = true;
				if items.last().is_some_and(|last| !goes_with_space(last)) {
					space = Some(span);
				}
				continue;
			}
			if self.such_that(&items, after_space) {
				self.begin_symbol();
				items.push(self.operator(2, sym::SUCH_THAT, ueb::SUCH_THAT.name));
				(space, after_space) = (None, false);
				continue;
			}
			if self.contracted_name().is_none()
				&& self.contracted_word().is_none()
				&& let Some((close, count)) = self.close_at(self.pos)
			{
				if self.ends_row(close, &items) {
					break;
				}
				if close != Close::Bar {
					let stray = self.stray(close, count);
					items.push(stray);
					(space, after_space) = (None, false);
					continue;
				}
			}
			let before = items.len();
			let mut spaced_word = items.last().is_some_and(ends_in_text);
			if let Some(word) = self.word_at(&items, space.is_some()) {
				self.word(&mut items, space.is_some(), word);
				spaced_word = true;
			} else if self.full_stop_after_word(&mut items) {
				spaced_word = true;
			} else if self.at(self.pos, ueb::SUBSCRIPT) || self.at(self.pos, ueb::SUPERSCRIPT) {
				self.script(&mut items, after_space, depth);
			} else if self.at(self.pos, ueb::PRIME) {
				self.prime(&mut items, after_space, depth);
			} else if self.matches(self.pos, ueb::DEGREE.braille) {
				self.degree(&mut items, after_space, depth);
			} else if self.modifies_at(self.pos) {
				self.modifier(&mut items, after_space, depth);
			} else if self.at(self.pos, ueb::GROUPING_OPEN) {
				self.grouped_base(&mut items, owner, depth);
			} else {
				self.symbols(&mut items, owner, depth, false);
			}
			if let Some(span) = space.take()
				&& !spaced_word
				&& !before.checked_sub(1).is_some_and(|last| closes_quotation(&items[last]))
				&& items.get(before).is_some_and(|item| !goes_with_space(item))
			{
				self.sink.diag(
					DiagnosticCode::SignificantSpace,
					span,
					"only the spaces around signs of operation and comparison, after commas, and beside words, function \
					 names, and ellipses are understood; this one was passed over",
				);
			}
			after_space = false;
		}
		self.sealed = None;
		// In a proportion they can be nothing else.
		let doubtful = self.ratios.split_off(ratios);
		if !items.iter().any(|item| matches!(&item.kind, NodeKind::Operator(op) if op == sym::PROPORTION)) {
			doubtful.into_iter().for_each(|diagnostic| self.sink.diag_full(diagnostic));
		}
		items
	}

	/// True if a vertical bar is at `pos` that means "such that". Only the spaces show that: the other bars have no space after them if they are left ones, and none before them if they are right ones or stand for an operation.
	fn such_that(&self, items: &[Node], after_space: bool) -> bool {
		let after_space = after_space || self.spaced_bar();
		if !self.matches(self.pos, BAR.braille) || self.open.last() == Some(&Open::Bar) {
			return false;
		}
		let end = self.pos + 2;
		let spaced_after = self.at(end, Cell::BLANK)
			|| self.close_at(end).is_some_and(|(close, _)| close != Close::Bar && self.ends_row(close, items));
		let ends = self.ends_at(end);
		(after_space && (spaced_after || (ends && such_that_is_due(items))))
			|| (items.is_empty() && self.at(end, Cell::BLANK))
	}

	/// True if the input, or the passage it is in, ends at `i`.
	fn ends_at(&self, i: usize) -> bool {
		i >= self.cells.len() || (self.at(i, ueb::GRADE1) && self.at(i + 1, ueb::TERMINATOR))
	}

	/// True if a vertical bar with a space on each side is at `pos`, or one with a space before it and nothing after it yet.
	fn spaced_bar(&self) -> bool {
		self.matches(self.pos, BAR.braille)
			&& self.pos > 0
			&& self.at(self.pos - 1, Cell::BLANK)
			&& (self.at(self.pos + 2, Cell::BLANK) || self.ends_at(self.pos + 2))
	}

	fn stray(&mut self, close: Close, count: usize) -> Node {
		let grade1 = self.begin_symbol();
		let (what, contraction) = match close {
			Close::Bracket(sign) => {
				let node = self.operator(count, sign.print, sign.name);
				let message = format!("{:?} closes nothing", sign.print);
				let span = self.sink.span(node.id);
				self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnmatchedClose, span, message).with_node(node.id));
				return node;
			}
			Close::FractionLine => ("fraction line", None),
			Close::Fraction => ("closing fraction indicator", Some("with")),
			Close::Radical => ("close radical", Some("ing")),
			Close::Grouping => ("closing braille grouping indicator", Some("ar")),
			Close::Bar => unreachable!("a bar that does not close opens"),
		};
		match contraction {
			Some(contraction) if !grade1 => {
				let message = format!("the contraction {contraction:?} is not supported; only mathematics is read");
				self.unknown(count, DiagnosticCode::UnsupportedConstruct, message)
			}
			_ => {
				let message = format!("a {what} with nothing open for it to belong to");
				self.unknown(count, DiagnosticCode::UnmatchedClose, message)
			}
		}
	}

	/// The function name in its contracted spelling at `pos`, with the number of cells.
	fn contracted_name(&self) -> Option<(&'static str, usize)> {
		if self.in_grade1() || self.letter_end == Some(self.pos) {
			return None;
		}
		// `>g` might be a closing grouping indicator and the letter g.
		if self.at(self.pos, ueb::GROUPING_CLOSE) && self.ends_row(Close::Grouping, &[]) {
			return None;
		}
		ueb::CONTRACTED_NAMES.iter().find_map(|&(name, braille)| {
			let end = self.pos + braille.len();
			(self.matches(self.pos, braille) && self.cell(end).and_then(cell_letter).is_none())
				.then_some((name, braille.len()))
		})
	}

	fn too_deep(&mut self, count: usize) -> Node {
		let message = "this is nested too deeply; its opening sign was kept as unparsed braille".to_string();
		self.unknown(count, DiagnosticCode::NestingTooDeep, message)
	}

	/// Reads the symbol at `pos`, which is not a closing sign for anything open, a level indicator, or a prime. Adds one item or, for letters side by side, several. With `one`, only ever adds one.
	fn symbols(&mut self, items: &mut Vec<Node>, owner: NodeId, depth: usize, one: bool) {
		let Some(cell) = self.cell(self.pos) else {
			let count = self.cells[self.pos..].iter().take_while(|c| c.0.is_none()).count();
			self.begin_symbol();
			let message = "this is not a six-dot braille cell".to_string();
			items.push(self.unknown(count, DiagnosticCode::InvalidCharacter, message));
			return;
		};
		if let Some(&(face, braille, label)) =
			ueb::TYPEFORMS.iter().find(|(_, braille, _)| self.matches(self.pos, braille))
		{
			return self.styled(items, owner, depth, face, braille.len(), label);
		}
		if !one && let Some((name, count)) = self.contracted_name() {
			self.begin_symbol();
			items.push(self.function_name(name, count));
		} else if cell_letter(cell).is_some() {
			self.letters(items, one);
		} else if let Some(sign) = [&INFINITY, &EMPTY_SET, &ueb::PARTIAL, &ueb::NABLA, &ueb::ANGLE]
			.into_iter()
			.chain(&ueb::CURRENCY)
			.find(|sign| self.matches(self.pos, sign.braille))
		{
			self.begin_symbol();
			items.push(self.sign_identifier(sign, sign.braille.len()));
		} else if self.matches(self.pos, ueb::CONTOUR_INTEGRAL.braille) {
			self.begin_symbol();
			let sign = &ueb::CONTOUR_INTEGRAL;
			items.push(self.operator(sign.braille.len(), sign.print, sign.name));
		} else if let Some(sign) = self.sign_at(self.pos, ueb::CIRCLED) {
			items.push(self.shape(sign));
		} else if let Some(sign) = self.sign_at(self.pos, ueb::SHAPES).filter(|_| self.shape_ends()) {
			items.push(self.shape(sign));
		} else if self.matches(self.pos, ueb::PERCENT.braille) {
			self.begin_symbol();
			items.push(self.operator(2, sym::PERCENT, ueb::PERCENT.name));
		} else if cell == ueb::INTEGRAL {
			let most = if one { 1 } else { 3 };
			let count = (0..most).take_while(|&k| self.at(self.pos + k, ueb::INTEGRAL)).count();
			let grade1 = self.begin_symbol();
			let (print, label) = match count {
				1 => (sym::INTEGRAL, "integral sign"),
				2 => (sym::DOUBLE_INTEGRAL, "double integral sign"),
				_ => (sym::TRIPLE_INTEGRAL, "triple integral sign"),
			};
			let node = self.operator(count, print, label);
			self.needs_grade1(grade1, self.sink.span(node.id), "an integral sign", "the");
			items.push(node);
		} else if let Some(sign) = self.sign_at(self.pos, SIGNS).filter(|_| cell == ueb::NUMERIC) {
			items.push(self.sign(sign));
		} else if cell == ueb::NUMERIC {
			items.push(self.number());
		} else if cell == ueb::FRACTION_OPEN {
			items.push(self.fraction(depth));
		} else if cell == ueb::RADICAL_OPEN {
			items.push(self.radical(depth));
		} else if let Some(sign) = self
			.sign_at(self.pos, BRACKETS)
			.filter(|s| sym::is_open_delimiter(s.print) && (s.print != sym::OPEN_ANGLE || self.angle_opens(self.pos)))
		{
			items.push(self.bracket(sign, depth));
		} else if self.matches(self.pos, BAR.braille) {
			self.bar(items, depth, one);
		} else if let Some(sign) = self.sign_at(self.pos, SIGNS) {
			items.push(self.sign(sign));
		} else if self.matches(self.pos, ueb::BLANK_LINE.braille) {
			self.begin_symbol();
			items.push(self.operator(2, sym::BLANK, ueb::BLANK_LINE.name));
		} else if cell == ueb::DOTS46 {
			items.push(self.greek(1, false));
		} else if let Some(mark) = self.quotation_mark() {
			items.push(mark);
		} else if let Some(sign) = self.sign_at(self.pos, DASHES) {
			self.begin_symbol();
			items.push(self.operator(sign.braille.len(), sign.print, sign.name));
			// RUEB 2.6.1 and 6.5.1.
			(self.numeric, self.only_brackets) = (false, true);
		} else if cell == ueb::CAPITAL {
			self.capital(items, owner, one);
		} else if cell == ueb::FACTORIAL {
			let between = self.between_letters();
			let grade1 = self.begin_symbol() || !between;
			items.push(self.operator(1, sym::FACTORIAL, "factorial sign"));
			self.needs_grade1(grade1, self.span(self.pos - 1, self.pos), "a factorial sign", "ff");
		} else if cell == ueb::COMMA {
			let between = self.between_letters();
			let grade1 = self.begin_symbol() || !between;
			items.push(self.operator(1, sym::COMMA, "comma"));
			self.needs_grade1(grade1, self.span(self.pos - 1, self.pos), "a comma", "ea");
		} else if self.matches(self.pos, "444") {
			self.begin_symbol();
			items.push(self.operator(3, sym::ELLIPSIS, "ellipsis"));
		} else if let Some(sign) = self.sign_at(self.pos, PUNCTUATION)
			&& (cell != ueb::QUOTE || !self.only_brackets || self.in_grade1())
		{
			let mark = self.punctuation(sign, items);
			items.push(mark);
		} else if cell == ueb::HYPHEN {
			// GTM 3.2.1. A hyphen also ends the grade 1 mode that a numeral sets (RUEB 6.5.1).
			self.begin_symbol();
			self.numeric = false;
			items.push(self.operator(1, sym::MINUS, "hyphen"));
			let span = self.span(self.pos - 1, self.pos);
			let diagnostic = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "a hyphen, read as a minus sign")
				.with_alternatives(&["a hyphen, which is not supported"]);
			self.sink.diag_full(diagnostic);
		} else {
			items.push(self.unsupported());
		}
	}

	/// A typeform symbol indicator in `count` cells, and the letter it sets in `face` (RUEB 9.2). The indicator is the letter's. Before anything but a letter it is passed over, and reported.
	fn styled(
		&mut self,
		items: &mut Vec<Node>,
		owner: NodeId,
		depth: usize,
		face: Face,
		count: usize,
		label: &'static str,
	) {
		if depth >= self.sink.max_depth() {
			items.push(self.too_deep(count));
			return;
		}
		let from = self.sink.mark();
		let span = self.take(count, owner, Part::Extra, label);
		self.indicators(owner);
		if self.pos >= self.cells.len() {
			let message = format!("a {label} with nothing after it yet");
			self.sink.diag(DiagnosticCode::PartialToken, span, message);
			return;
		}
		let before = items.len();
		self.symbols(items, owner, depth + 1, true);
		let letter = match items.get_mut(before..) {
			Some([letter]) => Some(letter),
			_ => None,
		};
		let styled = letter.and_then(|letter| {
			let c = single_char(match &letter.kind {
				NodeKind::Identifier(text) => text,
				_ => return None,
			})?;
			letters::letter_spelling(c)?;
			letter.kind = NodeKind::Identifier(faces::styled(face, c)?.to_string());
			Some(letter.id)
		});
		// What was not read has been reported already.
		let unread = items[before..].iter().all(|item| matches!(item.kind, NodeKind::Unknown { .. }));
		match styled {
			Some(id) => self.sink.give(from..from + 1, id, false),
			None if unread => {}
			None => {
				let message = format!("a {label} is read only before a letter; here it was passed over");
				self.sink.diag(DiagnosticCode::UnsupportedConstruct, span, message);
			}
		}
	}

	/// A sign that stands for a thing, as `∞` does, in `count` cells.
	fn sign_identifier(&mut self, sign: &'static Sign, count: usize) -> Node {
		let id = self.sink.fresh();
		let span = self.take(count, id, Part::Atom, sign.name);
		self.sink.node_with(id, NodeKind::Identifier(sign.print.to_string()), span)
	}

	/// True if the shape at `pos` is all of its symbol: a polygon may have more digits, and GTM 14.3 puts one symbol together from several.
	fn shape_ends(&self) -> bool {
		let Some(sign) = self.sign_at(self.pos, ueb::SHAPES) else { return false };
		let end = self.pos + sign.braille.len();
		let digits = self.cell(end - 1).and_then(ueb::cell_digit).is_some();
		!(digits && self.cell(end).and_then(ueb::cell_digit).is_some())
			&& !self.cell(end).is_some_and(|c| matches!(c.to_ascii(), '[' | '=' | ']' | '&'))
	}

	/// Reads a shape and its terminator (GTM 14.1), or a sign of operation in a circle, which ends as a shape does (GTM 14.3.1).
	fn shape(&mut self, sign: &'static Sign) -> Node {
		let grade1 = self.begin_symbol();
		let count = sign.braille.len();
		let terminated = self.at(self.pos + count, ueb::SHAPE_TERMINATOR);
		let node = if operator_class(sign.print) == OperatorClass::Operation {
			self.operator(count + usize::from(terminated), sign.print, sign.name)
		} else {
			self.sign_identifier(sign, count + usize::from(terminated))
		};
		let span = self.sink.span(node.id);
		if sign.braille.starts_with('$') {
			self.needs_grade1(grade1, span, "a shape", "ed");
		}
		if !terminated && !self.ends_at(self.pos) && !self.at(self.pos, Cell::BLANK) {
			self.sink.diag(
				DiagnosticCode::MissingIndicator,
				span,
				"a shape with anything but a space after it takes the shape terminator (GTM 14.1.2)",
			);
		}
		node
	}

	/// The closing quotation mark at `i`, if there is one.
	fn closing_quote_at(&self, i: usize) -> Option<&'static Sign> {
		self.sign_at(i, QUOTES).filter(|sign| operator_class(sign.print) == OperatorClass::CloseQuote)
	}

	/// [`Parser::alone_after`] for a quotation mark. Several in a row are in front of the same thing, which is looked at once.
	fn alone(&mut self, i: usize) -> bool {
		if let Some((end, alone)) = self.alone_until
			&& i <= end
		{
			return alone;
		}
		let end = (i..self.cells.len()).find(|&j| !self.at(j, ueb::QUOTE)).unwrap_or(self.cells.len());
		let alone = self.alone_after(end);
		self.alone_until = Some((end, alone));
		alone
	}

	/// Reads the quotation mark at `pos`, if there is one.
	fn quotation_mark(&mut self) -> Option<Node> {
		let sign = self.sign_at(self.pos, QUOTES)?;
		let end = self.pos + sign.braille.len();
		let opens = operator_class(sign.print) == OperatorClass::OpenQuote;
		let only_brackets = self.only_brackets;
		if sign.braille.len() == 1 {
			// RUEB 7.6.7 and 7.6.9: the opening mark is at the beginning of a word, with no grade 1 indicator straight before it. Anywhere else the cell is a question mark.
			let indicator = self.pos > 0 && self.at(self.pos - 1, ueb::GRADE1);
			if opens && (!only_brackets || indicator) {
				return None;
			}
			// RUEB 7.6.8: standing alone they are the words "his" and "was".
			if only_brackets && self.alone(end) {
				return None;
			}
		}
		// A single one that stands alone is a word too (RUEB 7.6.10).
		let word = sign.braille.starts_with(',') && only_brackets && self.alone(end);
		let grade1 = self.begin_symbol() || !word;
		let node = self.operator(sign.braille.len(), sign.print, sign.name);
		self.needs_grade1(grade1, self.sink.span(node.id), "a quotation mark", if opens { "His" } else { "Was" });
		// RUEB 2.6.2.
		self.only_brackets = only_brackets && opens;
		Some(node)
	}

	/// Reads a mark of punctuation or a ratio sign.
	fn punctuation(&mut self, sign: &'static Sign, items: &[Node]) -> Node {
		let starts = self.only_brackets;
		let after_digit = self.numeric && self.pos > 0 && self.cell(self.pos - 1).and_then(ueb::cell_digit).is_some();
		let between = self.between_letters();
		let grade1 = self.begin_symbol();
		let node = self.operator(1, sign.print, sign.name);
		let span = self.sink.span(node.id);
		let indicators = (self.pos..self.cells.len()).take_while(|&i| self.at(i, ueb::GRADE1)).count();
		let spaced_after = self.ends_at(self.pos) || self.at(self.pos, Cell::BLANK);
		let next = self.pos + indicators;
		let contraction = match sign.print {
			sym::SEMICOLON if starts => Some("be"),
			sym::SEMICOLON if between => Some("bb"),
			sym::COLON if starts && !spaced_after => Some("con"),
			sym::COLON if between => Some("cc"),
			sym::PERIOD if starts && !spaced_after => Some("dis"),
			_ => None,
		};
		if let Some(contraction) = contraction {
			self.needs_grade1(grade1, span, "a mark of punctuation", contraction);
		}
		if sign.print == sym::PERIOD && after_digit {
			let diagnostic =
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a full stop after a numeral")
					.with_alternatives(&["a decimal point at the end of the numeral"])
					.with_node(node.id);
			self.sink.diag_full(diagnostic);
		}
		// The ratio sign is the same cell. Print has no space after it (GTM 3.1.1), and one after a colon (GTM 11.5.5).
		let mark = self.at(next, ueb::COMMA) || self.sign_at(next, PUNCTUATION).is_some();
		let between_operands = ends_operand(items) && !spaced_after && !mark && self.close_at(next).is_none();
		if sign.print != sym::COLON || !between_operands {
			return node;
		}
		let diagnostic = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a ratio sign")
			.with_alternatives(&["a colon that is punctuation"])
			.with_node(node.id);
		self.ratios.push(diagnostic);
		self.sink.node_with(node.id, NodeKind::Operator(sym::RATIO.to_string()), span)
	}

	/// Keeps a symbol this crate does not know: any prefixes and the cell after them (RUEB 2.1).
	fn unsupported(&mut self) -> Node {
		let grade1 = self.begin_symbol();
		let prefixes = (self.pos..self.cells.len()).take_while(|&i| self.cell(i).is_some_and(is_prefix)).count();
		let end = self.pos + prefixes;
		if self.at(end, ueb::ARROW) && (grade1 || prefixes > 0) {
			return self.other_arrow(end + 1);
		}
		let filled = prefixes == 0
			|| (self.pos..end).all(|i| self.cell(i).is_some_and(|c| matches!(c.to_ascii(), '_' | '.' | '@')));
		if self.at(end, ueb::SHAPE) && filled && (grade1 || prefixes > 0) {
			return self.other_shape(end + 1);
		}
		if end >= self.cells.len() && prefixes > 0 {
			let message = "the input ends in the middle of a symbol".to_string();
			return self.unknown(prefixes, DiagnosticCode::PartialToken, message);
		}
		// A space, an indicator, or a character that is not braille does not end a symbol.
		let complete = self.cell(end).is_some_and(|c| c != Cell::BLANK && c != ueb::GRADE1);
		let count = (prefixes + usize::from(complete)).max(1);
		let message = if prefixes == 0 && !grade1 {
			"this is a contraction or a mark of punctuation, which are not supported; only mathematics is read"
		} else {
			"this symbol is not supported; it was kept as it is"
		};
		self.unknown(count, DiagnosticCode::UnsupportedConstruct, message.to_string())
	}

	/// Keeps a shape this crate does not know, whose indicator ends before `i`, up to its terminator or the space after it (GTM 14).
	fn other_shape(&mut self, mut i: usize) -> Node {
		let begun = (i..self.cells.len()).all(|k| self.cell(k).is_some_and(|c| c == ueb::NUMERIC || is_prefix(c)));
		if begun {
			let message = "the input ends in the middle of a shape".to_string();
			return self.unknown(self.cells.len() - self.pos, DiagnosticCode::PartialToken, message);
		}
		while self.cell(i).is_some_and(|c| c != Cell::BLANK && c != ueb::SHAPE_TERMINATOR && c != ueb::GRADE1) {
			i += 1;
		}
		i += usize::from(self.at(i, ueb::SHAPE_TERMINATOR));
		let message = "this shape is not supported; it was kept as it is".to_string();
		self.unknown(i - self.pos, DiagnosticCode::UnsupportedConstruct, message)
	}

	/// Keeps an arrow this crate does not know, whose indicator ends before `i`: its shaft and tips, up to the cell for its direction (GTM 13).
	fn other_arrow(&mut self, mut i: usize) -> Node {
		let component = |c: Cell| {
			matches!(c.to_ascii(), '3' | '7' | '1' | '9' | '5' | '4' | '0' | 'R' | 'W' | '&' | 'Y' | '\\' | '@' | ',')
		};
		while self.cell(i).is_some_and(component) {
			i += 1;
		}
		if i >= self.cells.len() {
			let message = "the input ends in the middle of an arrow".to_string();
			return self.unknown(i - self.pos, DiagnosticCode::PartialToken, message);
		}
		let directed =
			self.cell(i).is_some_and(|c| matches!(c.to_ascii(), 'O' | '[' | '+' | '%' | 'S' | '<' | ':' | '>'));
		let message = "this arrow is not supported; it was kept as it is".to_string();
		self.unknown(i + usize::from(directed) - self.pos, DiagnosticCode::UnsupportedConstruct, message)
	}

	fn sign(&mut self, sign: &'static Sign) -> Node {
		let starts = self.pos == 0 || self.at(self.pos - 1, Cell::BLANK) || self.only_brackets;
		let grade1 = self.begin_symbol();
		let node = self.operator(sign.braille.len(), sign.print, sign.name);
		if ueb::cells(sign.braille).first() == Some(&ueb::ARROW) {
			self.needs_grade1(grade1, self.sink.span(node.id), "an arrow", "ou");
		} else if sign.print == sym::THEREFORE {
			self.needs_grade1(grade1, self.sink.span(node.id), "a therefore sign", "Child");
		}
		// A sign with something under or over it is not a bracket.
		let spaced_after = self.pos >= self.cells.len() || self.at(self.pos, Cell::BLANK) || self.modifies_at(self.pos);
		if sign.print == sym::LESS && starts && !spaced_after {
			// GTM 5: the angle brackets are the same cells, and unspaced from what they enclose.
			let diagnostic =
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.sink.span(node.id), "read as a less-than sign")
					.with_alternatives(&["an opening angle bracket, which is not supported"])
					.with_node(node.id);
			self.sink.diag_full(diagnostic);
		}
		node
	}

	fn function_name(&mut self, name: &str, count: usize) -> Node {
		let id = self.sink.fresh();
		let span = self.take(count, id, Part::Atom, "function name");
		self.letter_end = Some(self.pos);
		self.sink.node_with(id, NodeKind::Identifier(name.to_string()), span)
	}

	fn letter(&mut self, count: usize, letter: char, label: &'static str) -> Node {
		let id = self.sink.fresh();
		let span = self.take(count, id, Part::Atom, label);
		self.sink.node_with(id, NodeKind::Identifier(letter.to_string()), span)
	}

	/// RUEB 2.6.3: whether only closing punctuation comes between `i` and the next space or the end. An angle bracket is not in its list.
	fn alone_after(&self, mut i: usize) -> bool {
		loop {
			let Some(cell) = self.cell(i) else { return i >= self.cells.len() };
			i += if cell == Cell::BLANK || self.sign_at(i, DASHES).is_some() {
				return true;
			} else if let Some(quote) = self.closing_quote_at(i) {
				quote.braille.len()
			} else if cell == ueb::COMMA || cell == ueb::FACTORIAL || self.sign_at(i, PUNCTUATION).is_some() {
				1
			} else if matches!(self.close_at(i), Some((Close::Bracket(sign), _)) if sign.print != sym::CLOSE_ANGLE)
				|| ((cell == ueb::CAPITAL || cell == ueb::GRADE1) && self.at(i + 1, ueb::TERMINATOR))
			{
				2
			} else {
				return false;
			};
		}
	}

	/// Reports the letters from `start` to `end` if they stand alone and are a word in contracted braille.
	fn check_alone(&mut self, start: usize, end: usize, only_brackets: bool, grade1: bool) {
		if grade1 || !only_brackets || !self.alone_after(end) {
			return;
		}
		let letters = self.letters_at(start, end);
		if misreading(&letters) != Misreading::None {
			let message = format!(
				"read as {}, but standing alone without a grade 1 indicator {letters:?} is a word (RUEB 5.7)",
				if letters.len() == 1 { "a letter" } else { "letters" }
			);
			self.sink.diag(DiagnosticCode::MissingIndicator, self.span(start, end), message);
		}
	}

	/// Reads the letters at `pos`.
	fn letters(&mut self, items: &mut Vec<Node>, one: bool) {
		let start = self.pos;
		let end = if one { start + 1 } else { self.letters_end(start) };
		let after_letter = self.letter_end == Some(start);
		let only_brackets = self.only_brackets;
		let grade1 = self.begin_symbol();
		let text = self.letters_at(start, end);
		let name = FUNCTION_NAMES.iter().find(|name| **name == text);
		if let (Some(name), Capitals::Off) = (name, self.capitals) {
			let node = self.function_name(name, end - start);
			if after_letter {
				let diagnostic = Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					self.sink.span(node.id),
					format!("read as the function name {name:?}, though there is no space before it (GTM 9.3.3)"),
				)
				.with_alternatives(&["letters side by side"])
				.with_node(node.id);
				self.sink.diag_full(diagnostic);
			}
			items.push(node);
			return;
		}
		self.check_alone(start, end, only_brackets, grade1);
		for i in start..end {
			let Some(letter) = self.cell(i).and_then(cell_letter) else { break };
			let letter = if self.capitals == Capitals::Off { letter } else { letter.to_ascii_uppercase() };
			items.push(self.letter(1, letter, "letter"));
		}
		self.letter_end = Some(end);
		// GTM 9.3 puts a space between a function name and a letter. Without one, it cannot be told that a name was meant.
		let partly = FUNCTION_NAMES.iter().any(|name| text.starts_with(name) || text.ends_with(name));
		if partly && self.capitals == Capitals::Off {
			let message = format!("{text:?} is read as letters side by side");
			let diagnostic = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.span(start, end), message)
				.with_alternatives(&["a function name and letters, with the space between them left out"]);
			self.sink.diag_full(diagnostic);
		}
	}

	/// Reads a Greek letter whose dots 4-6 are `prefix - 1` cells from `pos`.
	fn greek(&mut self, prefix: usize, capital: bool) -> Node {
		let cell = self.cell(self.pos + prefix);
		let capital = capital || self.capitals != Capitals::Off;
		let Some(letter) = cell.and_then(|c| cell_greek(c, capital)) else { return self.unsupported() };
		let after_letter = self.letter_end == Some(self.pos);
		let grade1 = self.begin_symbol();
		let node = self.letter(prefix + 1, letter, "Greek letter");
		if after_letter && !capital && cell.is_some_and(ueb::is_final_groupsign) {
			let contraction = match cell.map(Cell::to_ascii) {
				Some('D') => "ound",
				Some('E') => "ance",
				Some('N') => "sion",
				Some('S') => "less",
				_ => "ount",
			};
			self.needs_grade1(grade1, self.sink.span(node.id), "a Greek letter", contraction);
		}
		node
	}

	/// Reads what begins with dot 6.
	fn capital(&mut self, items: &mut Vec<Node>, owner: NodeId, one: bool) {
		let letter_at = |parser: &Self, i: usize| {
			parser.cell(i).and_then(cell_letter).is_some()
				|| (parser.at(i, ueb::DOTS46) && parser.cell(i + 1).and_then(|c| cell_greek(c, true)).is_some())
		};
		let count = (0..3).take_while(|&k| self.at(self.pos + k, ueb::CAPITAL)).count();
		if count > 1 && letter_at(self, self.pos + count) {
			let (mode, label) = if count == 2 {
				(Capitals::Word, "capitalised word indicator")
			} else {
				(Capitals::Passage, "capitalised passage indicator")
			};
			// The grade 1 indicator before it is for the letters.
			self.take(count, owner, Part::Extra, label);
			self.capitals = mode;
			if self.at(self.pos, ueb::DOTS46) {
				items.push(self.greek(1, true));
			} else {
				self.letters(items, one);
			}
			return;
		}
		// A single capital letter ends capitals mode (RUEB 8.4.2).
		if self.capitals == Capitals::Word {
			self.capitals = Capitals::Off;
		}
		if self.at(self.pos + 1, ueb::DOTS46) && letter_at(self, self.pos + 1) {
			items.push(self.greek(2, true));
			return;
		}
		let Some(letter) = self.cell(self.pos + 1).and_then(cell_letter) else {
			items.push(self.unsupported());
			return;
		};
		let start = self.pos + 1;
		let end = self.letters_end(start);
		let only_brackets = self.only_brackets;
		// `Sin` and the like, which the tree has no place for.
		let spelled = self.letters_at(start, end);
		let name = (is_function_name(&spelled).then_some((spelled.as_str(), end - start))).or_else(|| {
			let contracted = ueb::CONTRACTED_NAMES.iter().find(|(_, braille)| {
				!self.in_grade1()
					&& self.matches(start, braille)
					&& self.cell(start + braille.len()).and_then(cell_letter).is_none()
			});
			contracted.map(|&(name, braille)| (name, braille.len()))
		});
		if let Some((name, count)) = name.filter(|_| !one) {
			let mut name = name.to_string();
			name[..1].make_ascii_uppercase();
			self.begin_symbol();
			let node = self.function_name(&name, count + 1);
			let message = format!("a function name with a capital, {name:?}, is not supported");
			let span = self.sink.span(node.id);
			let diagnostic = Diagnostic::new(DiagnosticCode::UnsupportedConstruct, span, message).with_node(node.id);
			self.sink.diag_full(diagnostic);
			items.push(node);
			return;
		}
		// Capitals one by one are a run of letters too.
		let mut run_end = end;
		while only_brackets && self.at(run_end, ueb::CAPITAL) && self.cell(run_end + 1).and_then(cell_letter).is_some()
		{
			run_end = self.letters_end(run_end + 1);
		}
		let grade1 = self.begin_symbol();
		if only_brackets {
			self.check_alone(start, run_end, true, grade1);
		}
		items.push(self.letter(2, letter.to_ascii_uppercase(), "letter"));
		self.letter_end = Some(self.pos);
	}

	/// Reads a numeral, or a simple numeric fraction (GTM 6.1).
	fn number(&mut self) -> Node {
		let digit_at = |p: &Self, i: usize| p.cell(i).and_then(ueb::cell_digit).is_some();
		let first = self.pos + 1;
		let begins = digit_at(self, first)
			|| ((self.at(first, ueb::POINT) || self.at(first, ueb::COMMA))
				&& (digit_at(self, first + 1) || first + 1 >= self.cells.len()))
			|| (self.at(first, ueb::POINT) && self.modified_digits_at(first + 1));
		if !begins && first >= self.cells.len() {
			self.begin_symbol();
			let message = "a numeric indicator with no digits yet".to_string();
			return self.unknown(1, DiagnosticCode::PartialToken, message);
		}
		if !begins {
			return self.unsupported();
		}
		self.begin_symbol();
		self.numeric = true;
		let start = self.here();
		let mark = self.sink.mark();
		let numerator = self.numeral(true);
		let starts_numeral = |p: &Self, i: usize| digit_at(p, i) || (p.at(i, ueb::POINT) && digit_at(p, i + 1));
		if !self.at(self.pos, ueb::NUMERIC_LINE)
			|| !(starts_numeral(self, self.pos + 1) || self.pos + 1 >= self.cells.len())
		{
			return numerator;
		}
		let id = self.sink.fresh();
		self.take(1, id, Part::Before(Slot::Denominator), "numeric fraction line");
		// The numeric indicator is all the opening the fraction has.
		self.sink.give(mark..mark + 1, id, false);
		self.sink.set_part(mark, Part::Open, "numeric indicator");
		let at = self.sink.span(numerator.id);
		let above = self.sink.node(NodeKind::Row(vec![numerator]), at);
		let closed = self.pos < self.cells.len();
		let below = if closed {
			let numeral = self.numeral(false);
			let at = self.sink.span(numeral.id);
			self.sink.node(NodeKind::Row(vec![numeral]), at)
		} else {
			self.sink.empty_row(self.here())
		};
		let kind = NodeKind::Fraction { numerator: Box::new(above), denominator: Some(Box::new(below)), closed };
		self.sink.node_with(id, kind, Span::new(start, self.here()))
	}

	fn numeral(&mut self, indicator: bool) -> Node {
		let id = self.sink.fresh();
		let start = self.here();
		if indicator {
			self.take(1, id, Part::Extra, "numeric indicator");
		}
		let mut text = String::new();
		loop {
			let digit = |i: usize| self.cell(i).and_then(ueb::cell_digit);
			let (c, count, label) = if let Some(c) = digit(self.pos) {
				(c, 1, "digit")
			} else if self.at(self.pos, ueb::DOT5)
				&& let Some(c) = digit(self.pos + 1)
			{
				// RUEB 6.6.
				text.push(' ');
				let part = Part::Char(text.len() as u32 - 1);
				self.take(1, id, part, "numeric space");
				(c, 1, "digit")
			} else if self.at(self.pos, ueb::COMMA)
				&& (digit(self.pos + 1).is_some()
					|| (text.ends_with(|c: char| c.is_ascii_digit()) && self.modified_digits_at(self.pos + 1)))
			{
				(',', 1, "comma in a numeral")
			} else if self.at(self.pos, ueb::POINT)
				&& (digit(self.pos + 1).is_some()
					|| (!text.contains('.')
						&& (text.is_empty()
							|| !(self.alone_after(self.pos + 1) || self.close_at(self.pos + 1).is_some()))
						&& !self.at(self.pos + 1, ueb::POINT)))
			{
				('.', 1, "decimal point")
			} else {
				break;
			};
			let part = Part::Char(text.len() as u32);
			self.take(count, id, part, label);
			text.push(c);
		}
		if text.is_empty() {
			// Only the numeric indicator and a comma, at the very end.
			let count = self.cells.len() - self.pos;
			let at = self.pos;
			self.take(count, id, Part::Char(0), "comma in a numeral");
			text.push(',');
			let message = "the input ends in the middle of a numeral";
			self.sink.diag(DiagnosticCode::PartialToken, self.span(at, self.pos), message);
		} else if is_numeral_start(&text) && self.modified_digits_at(self.pos) {
			// The rest of the numeral has something over or under it.
		} else if text == "." {
			let message = "the input ends in the middle of a numeral";
			self.sink.diag(DiagnosticCode::PartialToken, self.span(self.pos - 1, self.pos), message);
		} else if !is_grouped_number(&text) {
			let span = Span::new(start, self.here());
			let message = format!("the numeral {text:?} is written in a way this crate cannot translate");
			self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnsupportedConstruct, span, message).with_node(id));
		} else if text.ends_with('.') {
			let diagnostic = Diagnostic::new(
				DiagnosticCode::AmbiguousSymbol,
				self.span(self.pos - 1, self.pos),
				"read as a decimal point at the end of a numeral",
			)
			.with_alternatives(&["a full stop"])
			.with_node(id);
			self.sink.diag_full(diagnostic);
		}
		self.sink.node_with(id, NodeKind::Number(text), Span::new(start, self.here()))
	}

	fn fraction(&mut self, depth: usize) -> Node {
		if depth >= self.sink.max_depth() {
			self.begin_symbol();
			return self.too_deep(1);
		}
		let grade1 = self.begin_symbol();
		let (id, above, start) = (self.sink.fresh(), self.sink.fresh(), self.here());
		let span = self.take(1, id, Part::Open, "opening fraction indicator");
		self.needs_grade1(grade1, span, "an opening fraction indicator", "of");
		let content = self.here();
		self.open.push(Open::Numerator);
		let items = self.row(above, depth + 1);
		self.open.pop();
		let numerator = self.sink.node_with(above, NodeKind::Row(items), Span::new(content, self.here()));
		let mut denominator = None;
		if self.matches(self.pos, "./") {
			self.begin_symbol();
			self.take(2, id, Part::Before(Slot::Denominator), "general fraction line");
			let (below, content) = (self.sink.fresh(), self.here());
			self.open.push(Open::Denominator);
			let items = self.row(below, depth + 1);
			self.open.pop();
			let row = self.sink.node_with(below, NodeKind::Row(items), Span::new(content, self.here()));
			denominator = Some(Box::new(row));
		}
		let mut closed = false;
		if self.at(self.pos, ueb::FRACTION_CLOSE) {
			let grade1 = self.begin_symbol();
			let span = self.take(1, id, Part::Close, "closing fraction indicator");
			self.needs_grade1(grade1, span, "a closing fraction indicator", "with");
			closed = denominator.is_some();
			if !closed {
				let message = "the fraction is closed before its fraction line";
				self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnexpectedToken, span, message).with_node(id));
			}
		}
		let kind = NodeKind::Fraction { numerator: Box::new(numerator), denominator, closed };
		self.sink.node_with(id, kind, Span::new(start, self.here()))
	}

	fn radical(&mut self, depth: usize) -> Node {
		if depth >= self.sink.max_depth() {
			self.begin_symbol();
			return self.too_deep(1);
		}
		let grade1 = self.begin_symbol();
		let (id, start) = (self.sink.fresh(), self.here());
		let span = self.take(1, id, Part::Open, "open radical");
		self.needs_grade1(grade1, span, "an open radical", "sh");
		self.open.push(Open::Radical);
		self.indicators(id);
		// GTM 8.2: an index is a superscript straight after the sign.
		let index = self.at(self.pos, ueb::SUPERSCRIPT).then(|| {
			let (index, opening) = self.level_and_item(id, Slot::Index, depth);
			if let Some(opening) = opening {
				self.unclosed_grouping(opening);
			}
			Box::new(index)
		});
		let (row, content) = (self.sink.fresh(), self.here());
		let items = self.row(row, depth + 1);
		self.open.pop();
		let radicand = Box::new(self.sink.node_with(row, NodeKind::Row(items), Span::new(content, self.here())));
		let closed = self.at(self.pos, ueb::RADICAL_CLOSE);
		if closed {
			let grade1 = self.begin_symbol();
			let span = self.take(1, id, Part::Close, "close radical");
			self.needs_grade1(grade1, span, "a close radical", "ing");
		}
		self.sink.node_with(id, NodeKind::Radical { index, radicand, closed }, Span::new(start, self.here()))
	}

	fn bracket(&mut self, sign: &'static Sign, depth: usize) -> Node {
		let only_brackets = self.only_brackets;
		self.begin_symbol();
		if depth >= self.sink.max_depth() {
			return self.too_deep(2);
		}
		// RUEB 2.6.2 names round, square, and curly brackets, and not angle brackets.
		self.only_brackets = only_brackets && sign.print != sym::OPEN_ANGLE;
		let (id, row, start) = (self.sink.fresh(), self.sink.fresh(), self.here());
		self.take(2, id, Part::Open, sign.name);
		let content = self.here();
		self.open.push(if sign.print == sym::OPEN_ANGLE { Open::Angle } else { Open::Bracket });
		let items = self.row(row, depth + 1);
		let body = Box::new(self.sink.node_with(row, NodeKind::Row(items), Span::new(content, self.here())));
		// What is open is still open here, for the closing angle bracket, which closes only one.
		let found = self.close_at(self.pos);
		self.open.pop();
		let close = match found {
			Some((Close::Bracket(sign), count)) => {
				self.begin_symbol();
				self.take(count, id, Part::Close, sign.name);
				Some(sign.print.to_string())
			}
			_ => None,
		};
		let kind = NodeKind::Group { open: sign.print.to_string(), body, close };
		self.sink.node_with(id, kind, Span::new(start, self.here()))
	}

	/// Reads a vertical bar that does not close anything. See [`crate::bars`].
	fn bar(&mut self, items: &mut Vec<Node>, depth: usize, one: bool) {
		self.begin_symbol();
		let after_operand = ends_operand(items);
		// "Evaluated at": what is between two bars does not begin with a script, so this bar carries it.
		let mut next = self.pos + 2;
		while self.at(next, ueb::GRADE1) {
			next += 1;
		}
		let scripted = self.at(next, ueb::SUBSCRIPT) || self.at(next, ueb::SUPERSCRIPT);
		if one || (after_operand && scripted) {
			items.push(self.operator(2, sym::BAR, BAR.name));
			return;
		}
		if depth >= self.sink.max_depth() {
			items.push(self.too_deep(2));
			return;
		}
		if after_operand && could_pair_otherwise(items) {
			let diagnostic = Diagnostic::new(
				DiagnosticCode::AmbiguousSymbol,
				self.span(self.pos, self.pos + 2),
				"read as a left vertical bar",
			)
			.with_alternatives(&["a right vertical bar"]);
			self.sink.diag_full(diagnostic);
		}
		let (id, row, start, mark) = (self.sink.fresh(), self.sink.fresh(), self.here(), self.sink.mark());
		let bar_span = self.take(2, id, Part::Open, BAR.name);
		let content = self.here();
		self.open.push(Open::Bar);
		let inside = self.row(row, depth + 1);
		self.open.pop();
		// A right bar has no space before it, unless a function name or an ellipsis has one there. With a space on each side the next bar is "such that", and this one was a single one.
		let such_that = after_operand && self.spaced_bar() && such_that_is_due(&inside);
		let closed = !such_that && self.matches(self.pos, BAR.braille);
		if closed {
			self.begin_symbol();
			self.take(2, id, Part::Close, BAR.name);
		} else if self.pos < self.cells.len() || after_operand {
			// Something around the bar has closed, or the input ends and the bar comes after an operand, so it was not one of a pair. What `row` claimed for itself (spaces and indicators) goes to the bar.
			self.sink.set_part(mark, Part::Atom, BAR.name);
			self.sink.reassign(mark, row, id);
			let bar = self.sink.node_with(id, NodeKind::Operator(sym::BAR.to_string()), bar_span);
			if self.pos >= self.cells.len() {
				self.sink.diag_full(may_open(bar.id, bar_span));
			}
			items.push(bar);
			items.extend(inside);
			return;
		}
		let body = Box::new(self.sink.node_with(row, NodeKind::Row(inside), Span::new(content, self.here())));
		let close = closed.then(|| sym::BAR.to_string());
		let kind = NodeKind::Group { open: sym::BAR.to_string(), body, close };
		items.push(self.sink.node_with(id, kind, Span::new(start, self.here())));
	}

	/// Reads a row in grouping indicators that no level indicator comes before. They make several items the base of what follows.
	fn grouped_base(&mut self, items: &mut Vec<Node>, owner: NodeId, depth: usize) {
		let grade1 = self.begin_symbol();
		if depth >= self.sink.max_depth() {
			items.push(self.too_deep(1));
			return;
		}
		let start = self.here();
		let opening = self.take(1, owner, Part::Extra, "opening braille grouping indicator");
		self.needs_grade1(grade1, opening, "an opening braille grouping indicator", "gh");
		self.open.push(Open::Grouping);
		let mut inside = self.row(owner, depth + 1);
		self.open.pop();
		if !self.close_grouping(owner, Part::Extra) {
			self.unclosed_grouping(opening);
		}
		let span = Span::new(start, self.here());
		self.indicators(owner);
		let modifies = self.modifies_at(self.pos);
		let degree = self.matches(self.pos, ueb::DEGREE.braille);
		let applies =
			modifies || degree || [ueb::SUBSCRIPT, ueb::SUPERSCRIPT, ueb::PRIME].iter().any(|&c| self.at(self.pos, c));
		if applies && inside.len() != 1 {
			let row = self.sink.node(NodeKind::Row(inside), span);
			self.sealed = Some(row.id);
			items.push(row);
			// Whatever comes next takes the row for its base, so that no row is left directly inside another.
			if modifies {
				self.modifier(items, false, depth);
			} else if self.at(self.pos, ueb::PRIME) {
				self.prime(items, false, depth);
			} else if degree {
				self.degree(items, false, depth);
			} else {
				self.script(items, false, depth);
			}
		} else {
			self.sealed = match inside.as_slice() {
				[only] => Some(only.id),
				_ => None,
			};
			items.append(&mut inside);
		}
	}

	/// Reads the closing grouping indicator, if it is there.
	fn close_grouping(&mut self, owner: NodeId, part: Part) -> bool {
		let closed = self.at(self.pos, ueb::GROUPING_CLOSE);
		if closed {
			let grade1 = self.begin_symbol();
			let span = self.take(1, owner, part, "closing braille grouping indicator");
			self.needs_grade1(grade1, span, "a closing braille grouping indicator", "ar");
		}
		closed
	}

	/// Reports a grouping that the tree has no place to record as open.
	fn unclosed_grouping(&mut self, opening: Span) {
		let message = "this opening braille grouping indicator has not been closed";
		self.sink.diag(DiagnosticCode::UnclosedDelimiter, opening, message);
	}

	/// Reads a level indicator and the item it applies to (GTM 7.1), and gives the item as a row. If the item is in grouping indicators that are not closed, also gives where they open.
	fn level_and_item(&mut self, owner: NodeId, slot: Slot, depth: usize) -> (Node, Option<Span>) {
		let grade1 = self.begin_symbol();
		if self.capitals == Capitals::Word {
			self.capitals = Capitals::Off;
		}
		let (what, contraction, label) = match slot {
			Slot::Subscript => ("a subscript indicator", "en", "subscript indicator"),
			Slot::Under => ("", "", "directly below indicator"),
			Slot::Over => ("", "", "directly above indicator"),
			_ => ("a superscript indicator", "in", "superscript indicator"),
		};
		let places = matches!(slot, Slot::Under | Slot::Over);
		let span = self.take(1 + usize::from(places), owner, Part::Before(slot), label);
		if !places {
			self.needs_grade1(grade1, span, what, contraction);
		}
		self.letter_end = None;
		self.indicators(owner);
		let (row, start) = (self.sink.fresh(), self.here());
		let mut items = Vec::new();
		let mut unclosed = None;
		self.scripts += 1;
		let dots = if places { self.dots(owner, slot) } else { None };
		if let Some(dots) = dots {
			items.push(dots);
		} else if self.at(self.pos, ueb::GROUPING_OPEN) {
			let grade1 = self.begin_symbol();
			let opening = self.take(1, owner, Part::Extra, "opening braille grouping indicator");
			self.needs_grade1(grade1, opening, "an opening braille grouping indicator", "gh");
			self.open.push(Open::Script);
			items = self.row(row, depth + 1);
			self.open.pop();
			unclosed = (!self.close_grouping(owner, Part::After(slot))).then_some(opening);
		} else if self.pos < self.cells.len()
			&& !self.at(self.pos, Cell::BLANK)
			&& !self.at(self.pos, ueb::SUBSCRIPT)
			&& !self.at(self.pos, ueb::SUPERSCRIPT)
			&& self.close_at(self.pos).is_none_or(|(close, _)| close == Close::Bar && !self.ends_row(close, &[]))
		{
			if self.at(self.pos, ueb::PRIME) {
				self.begin_symbol();
				items.push(self.operator(1, sym::PRIME, "prime"));
			} else {
				self.symbols(&mut items, owner, depth + 1, true);
			}
		}
		self.scripts -= 1;
		let mut read = self.sink.node_with(row, NodeKind::Row(items), Span::new(start, self.here()));
		if self.scripts == 0 {
			// Here the two kinds of single bar look the same, as in print.
			let mut doubtful = Vec::new();
			settle(&mut read, false, &mut doubtful, &|id| self.sink.span(id));
			doubtful.into_iter().for_each(|diagnostic| self.sink.diag_full(diagnostic));
		}
		(read, unclosed)
	}

	/// Takes what a script or a prime applies to off the end of `items`: the last item, if it is something that can carry one.
	fn base(&mut self, items: &mut Vec<Node>, after_space: bool) -> Option<Node> {
		let carries = match &items.last()?.kind {
			NodeKind::Operator(op) => {
				// A bar with scripts is "evaluated at".
				self.sealed == items.last().map(|n| n.id)
					|| op == sym::BAR
					|| !matches!(
						operator_class(op),
						OperatorClass::Sign
							| OperatorClass::Operation
							| OperatorClass::Comparison
							| OperatorClass::Separator
							| OperatorClass::Open
							| OperatorClass::OpenQuote
					)
			}
			_ => true,
		};
		if carries && !after_space { items.pop() } else { None }
	}

	fn script(&mut self, items: &mut Vec<Node>, after_space: bool, depth: usize) {
		let slot = if self.at(self.pos, ueb::SUBSCRIPT) { Slot::Subscript } else { Slot::Superscript };
		if depth >= self.sink.max_depth() {
			self.begin_symbol();
			let node = self.too_deep(1);
			self.put_back(items, node);
			return;
		}
		let start = self.here();
		let base = self.base(items, after_space);
		let sealed = base.as_ref().is_some_and(|b| self.sealed == Some(b.id));
		if let Some(base @ Node { kind: NodeKind::Modified { .. }, .. }) = &base {
			self.check_grouped(base, None, self.span(self.pos, self.pos + 1));
		}
		// A script joins the one its base already has if the two are written as GTM 7.7 writes a subscript and a superscript together, from bottom to top, or if what is there is only primes.
		if let Some(Node { id, kind: NodeKind::Scripts { base: inner, sub, sup, open } }) = base {
			let only_primes = |sup: &Option<Box<Node>>| sup.as_deref().is_some_and(is_primes);
			let joins = !sealed
				&& match slot {
					Slot::Subscript => sub.is_none() && only_primes(&sup),
					_ => sup.is_none() || only_primes(&sup),
				};
			let whole = self.sink.span(id);
			if joins {
				let mark = self.sink.mark();
				let (mut row, unclosed) = self.level_and_item(id, slot, depth);
				let open = unclosed.map(|_| slot);
				let (sub, sup) = match (slot, sup) {
					(Slot::Subscript, sup) => (Some(Box::new(row)), sup),
					(_, None) => (sub, Some(Box::new(row))),
					(_, Some(mut primes)) => {
						// The primes and the rest are one superscript.
						if let (NodeKind::Row(first), NodeKind::Row(rest)) = (&mut primes.kind, &mut row.kind) {
							let (kept, dropped) = (primes.id, row.id);
							first.append(rest);
							self.sink.reassign(mark, dropped, kept);
							let span = self.sink.span(kept).cover(self.sink.span(dropped));
							let kind = std::mem::replace(&mut primes.kind, NodeKind::Row(Vec::new()));
							*primes = self.sink.node_with(kept, kind, span);
						}
						(sub, Some(primes))
					}
				};
				let kind = NodeKind::Scripts { base: inner, sub, sup, open };
				let node = self.sink.node_with(id, kind, Span::new(whole.start, self.here()));
				items.push(node);
				self.sealed = None;
				return;
			}
			let left = inner.is_empty_row();
			let base = Node { id, kind: NodeKind::Scripts { base: inner, sub, sup, open } };
			// After a left script comes another one.
			let base = if left {
				items.push(base);
				None
			} else {
				Some(base)
			};
			self.wrap(items, base, slot, start, depth);
			return;
		}
		self.wrap(items, base, slot, start, depth);
	}

	/// Puts `node` at the end of `items`, after a row left there to be a base has been taken apart: a row must not hold another.
	fn put_back(&mut self, items: &mut Vec<Node>, node: Node) {
		if items.last().is_some_and(|last| last.row_items().is_some())
			&& let Some(Node { id, kind: NodeKind::Row(inner) }) = items.pop()
		{
			// Nothing belongs to the row itself: see `grouped_base`.
			let _ = id;
			items.extend(inner);
		}
		items.push(node);
	}

	/// Makes a new `Scripts` node around `base`.
	fn wrap(&mut self, items: &mut Vec<Node>, base: Option<Node>, slot: Slot, start: usize, depth: usize) {
		let base = self.checked_base(items, base, start, depth);
		let id = self.sink.fresh();
		let start = self.sink.span(base.id).start;
		let (row, unclosed) = self.level_and_item(id, slot, depth);
		let (row, open) = (Some(Box::new(row)), unclosed.map(|_| slot));
		let (sub, sup) = if slot == Slot::Subscript { (row, None) } else { (None, row) };
		let kind = NodeKind::Scripts { base: Box::new(base), sub, sup, open };
		items.push(self.sink.node_with(id, kind, Span::new(start, self.here())));
		self.sealed = None;
	}

	/// `base`, or an empty row if there is none or it is too tall to carry scripts here, in which case it goes back where it was.
	fn checked_base(&mut self, items: &mut Vec<Node>, base: Option<Node>, at: usize, depth: usize) -> Node {
		match base {
			Some(base) if self.sink.can_wrap(&base, depth) => base,
			Some(base) => {
				let span = self.sink.span(base.id);
				let message = "this is nested too deeply to carry another script; what follows was given no base";
				self.sink.diag(DiagnosticCode::NestingTooDeep, span, message);
				match base.kind {
					NodeKind::Row(inner) => items.extend(inner),
					_ => items.push(base),
				}
				self.sink.empty_row(at)
			}
			None => self.sink.empty_row(at),
		}
	}

	/// Reads a prime (GTM 11), which is the beginning of a superscript in the tree.
	fn prime(&mut self, items: &mut Vec<Node>, after_space: bool, depth: usize) {
		if !after_space && self.open.last() == Some(&Open::Script) && leading_primes(items) == items.len() {
			// The primes that begin a superscript, inside its grouping indicators. They mark what the superscript is on.
			self.begin_symbol();
			items.push(self.operator(1, sym::PRIME, "prime"));
			return;
		}
		let start = self.here();
		let base = self.base(items, after_space);
		let sealed = base.as_ref().is_some_and(|b| self.sealed == Some(b.id));
		if let Some(base) = base.as_ref().filter(|base| self.placed.is_some_and(|(id, _)| id == base.id)) {
			self.check_grouped(base, None, self.span(self.pos, self.pos + 1));
		}
		let between = self.between_letters();
		let grade1 = self.begin_symbol() || !between;
		let prime = self.operator(1, sym::PRIME, "prime");
		let span = self.sink.span(prime.id);
		self.needs_grade1(grade1, span, "a prime", "gg");
		self.letter_end = None;
		let Some(base) = base else {
			let message = "a prime with nothing before it to mark";
			self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnexpectedToken, span, message).with_node(prime.id));
			items.push(prime);
			return;
		};
		let joins = !sealed
			&& match &base.kind {
				NodeKind::Scripts { sup: None, .. } => true,
				NodeKind::Scripts { sup: Some(sup), .. } => is_primes(sup),
				_ => false,
			};
		if joins && let Node { id, kind: NodeKind::Scripts { base, sub, sup, open } } = base {
			let whole = self.sink.span(id);
			let row = match sup {
				Some(sup) => {
					let at = self.sink.span(sup.id).cover(span);
					let (id, mut primes) = match *sup {
						Node { id, kind: NodeKind::Row(primes) } => (id, primes),
						other => (self.sink.fresh(), vec![other]),
					};
					primes.push(prime);
					self.sink.node_with(id, NodeKind::Row(primes), at)
				}
				None => self.sink.node(NodeKind::Row(vec![prime]), span),
			};
			let kind = NodeKind::Scripts { base, sub, sup: Some(Box::new(row)), open };
			items.push(self.sink.node_with(id, kind, Span::new(whole.start, self.here())));
		} else {
			// The superscript the prime makes is one more level, as any is.
			if depth >= self.sink.max_depth() || !self.sink.can_wrap(&base, depth) {
				let message = "this is nested too deeply for the prime to be attached to it";
				self.sink.diag(DiagnosticCode::NestingTooDeep, span, message);
				match base.kind {
					NodeKind::Row(inner) => items.extend(inner),
					_ => items.push(base),
				}
				items.push(prime);
			} else {
				let begin = self.sink.span(base.id).start.min(start);
				let row = self.sink.node(NodeKind::Row(vec![prime]), span);
				let kind = NodeKind::Scripts { base: Box::new(base), sub: None, sup: Some(Box::new(row)), open: None };
				items.push(self.sink.node(kind, Span::new(begin, self.here())));
			}
		}
		self.sealed = None;
	}
}

impl Parser<'_> {
	/// Reads a degree sign (RUEB 3.11). In the tree it is a ring in a superscript on what comes before it, or on nothing, as in `°C`.
	fn degree(&mut self, items: &mut Vec<Node>, after_space: bool, depth: usize) {
		let start = self.here();
		let base = self.base(items, after_space);
		let sealed = base.as_ref().is_some_and(|b| self.sealed == Some(b.id));
		self.sealed = None;
		self.begin_symbol();
		self.letter_end = None;
		let sign = &ueb::DEGREE;
		let ring = self.operator(sign.braille.len(), sign.print, sign.name);
		let span = self.sink.span(ring.id);
		let row = self.sink.node(NodeKind::Row(vec![ring]), span);
		let base = match base {
			Some(Node { id, kind: NodeKind::Scripts { base, sub, sup: None, open: None } }) if !sealed => {
				let whole = self.sink.span(id);
				let kind = NodeKind::Scripts { base, sub, sup: Some(Box::new(row)), open: None };
				items.push(self.sink.node_with(id, kind, Span::new(whole.start, self.here())));
				return;
			}
			Some(base) if depth >= self.sink.max_depth() || !self.sink.can_wrap(&base, depth) => {
				let message = "this is nested too deeply for the degree sign to be attached to it";
				self.sink.diag(DiagnosticCode::NestingTooDeep, span, message);
				match base.kind {
					NodeKind::Row(inner) => items.extend(inner),
					_ => items.push(base),
				}
				self.sink.empty_row(start)
			}
			Some(base) => base,
			None => self.sink.empty_row(start),
		};
		let begin = self.sink.span(base.id).start.min(start);
		let kind = NodeKind::Scripts { base: Box::new(base), sub: None, sup: Some(Box::new(row)), open: None };
		items.push(self.sink.node(kind, Span::new(begin, self.here())));
	}
}

fn opens_quotation(item: &Node) -> bool {
	matches!(&item.kind, NodeKind::Operator(op) if operator_class(op) == OperatorClass::OpenQuote)
}

fn closes_quotation(item: &Node) -> bool {
	matches!(&item.kind, NodeKind::Operator(op) if operator_class(op) == OperatorClass::CloseQuote)
}

/// True if a space beside `item` is one that UEB puts there: beside a sign of comparison or operation (GTM 3.1), after a comma, or beside a function name (GTM 9.3) or an ellipsis. The example in GTM 11.5.5 has one before a quantifier, as its print does.
fn goes_with_space(item: &Node) -> bool {
	match &item.kind {
		NodeKind::Operator(op) => {
			op == sym::QUESTION
				|| matches!(
					operator_class(op),
					OperatorClass::Sign
						| OperatorClass::Operation
						| OperatorClass::Comparison
						| OperatorClass::Separator
						| OperatorClass::OpenQuote
						| OperatorClass::Prefix
						| OperatorClass::Ellipsis
				)
		}
		NodeKind::Modified { base, .. } => goes_with_space(base),
		// GTM 14.1.1 has a shape with a space after it.
		NodeKind::Identifier(text) if sym::is_shape(text) => true,
		_ => is_function_base(item),
	}
}
