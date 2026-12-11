//! Nemeth to tree.
//!
//! Nemeth is read in one pass over the cells, left to right, with an
//! explicit stack of the constructs that are open. A recursive-descent
//! parser does not fit well: a level indicator does not open a bracketed
//! region, it says which level is in effect from here on, and one indicator
//! can end several scripts at once and begin others.
//!
//! # The stack
//!
//! Each [`Frame`] collects the items of one row: the whole expression, the
//! body of a group, a numerator or denominator, an index or radicand, or a
//! subscript or superscript. The level in effect is not stored; it is the
//! sequence of script frames on the stack. A level indicator names a level
//! outright (Rule 14.4), and [`Parser::set_level`] pops and pushes script
//! frames until the stack agrees with it.
//!
//! # Reading the same cells differently
//!
//! Several cells mean different things in different places. The parser
//! decides by what came before, tracked in [`Context`]:
//!
//! * Dots 3-4-5-6 is the numeric indicator at the start, after a space, and
//!   after a minus sign in either of those places (Rule 3.3.1). Elsewhere it
//!   closes a fraction (Rule 13).
//! * Comparison signs are spaced (Rule 21.13), so their cells are a
//!   comparison sign only at the start, after a space, or after a left
//!   grouping sign. Elsewhere dots 4-6, 1-3 is the Greek letter kappa and
//!   dots 4-6, 2 begins the numeral `.1`.
//! * Digits directly after a letter on the baseline are its subscript
//!   (Rule 14.6).
//! * Dots 5-6 before a letter at the start or after a space is the
//!   English-letter indicator (Rule 6.3); elsewhere it is the subscript
//!   indicator.
//!
//! Where a choice between readings is a guess, a diagnostic of class
//! `Ambiguous` says so.
//!
//! # Tolerance
//!
//! The parser accepts braille that breaks the rules whenever it can still
//! tell what was meant, and reports it as `Malformed`: digits without a
//! numeric indicator, a closing indicator at the wrong level, a fraction
//! line that does not match its opening indicator. Anything still open when
//! the input ends stays open in the tree. Cells it cannot place are kept as
//! unknown nodes.

use super::{
	Step,
	symbols::{self as nem, COMPARISON_SIGNS, GROUPING_SIGNS, OPERATION_SIGNS, Sign},
};
use crate::{
	Notation, Options, Parsed,
	braille::{BrailleEncoding, Cell},
	diag::{Diagnostic, DiagnosticCode},
	map::Part,
	sink::Sink,
	symbols::{self as sym, OperatorClass, operator_class},
	text::Span,
	tree::{Node, NodeId, NodeKind, Slot},
};

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let encoding = options.nemeth.input.unwrap_or_else(|| BrailleEncoding::detect(input));
	let cells = input
		.char_indices()
		.map(|(start, ch)| {
			let cell = if ch.is_ascii_whitespace() { Some(Cell::BLANK) } else { encoding.decode(ch) };
			(cell, Span::new(start, start + ch.len_utf8()))
		})
		.collect();
	let mut sink = Sink::new(input, Notation::Nemeth, &options.limits);
	let root = Frame::new(FrameKind::Root, sink.fresh(), 0, 0);
	let mut parser = Parser { text: input, cells, sink, stack: vec![root], context: Context::Start };
	let mut i = 0;
	while i < parser.cells.len() {
		let frame = parser.top();
		let after_letter = std::mem::take(&mut frame.after_letter);
		let after_numeric_subscript = std::mem::take(&mut frame.after_numeric_subscript);
		let next = parser.step(i, after_letter, after_numeric_subscript);
		debug_assert!(next > i, "the parser must always move forward");
		i = next.max(i + 1);
	}
	parser.finish()
}

/// What came just before the cell being read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Context {
	/// Nothing yet, apart from spaces.
	Start,
	/// A space that does not follow a comparison sign.
	Space,
	/// A comparison sign.
	Comparison,
	/// The space after a comparison sign.
	ComparisonSpace,
	/// The multipurpose indicator that joins two comparison signs.
	Joined,
	/// A left grouping sign.
	Open,
	/// A minus sign at the start or after a space.
	LeadingMinus,
	/// The numeric indicator.
	Numeric,
	/// Something that was not understood. Whether a numeral after it takes
	/// the numeric indicator cannot be known, so either way is accepted.
	Unknown,
	Other,
}

impl Context {
	/// Rule 3.3.1: where a numeral takes the numeric indicator.
	fn wants_numeric_indicator(self) -> bool {
		matches!(self, Context::Start | Context::Space | Context::ComparisonSpace | Context::LeadingMinus)
	}

	/// Where the cells of a comparison sign are read as one.
	fn admits_comparison(self) -> bool {
		matches!(self, Context::Start | Context::Space | Context::ComparisonSpace | Context::Joined | Context::Open)
	}
}

enum FrameKind {
	Root,
	Group {
		open: &'static Sign,
	},
	/// Collecting the numerator until the fraction line, then the
	/// denominator.
	Fraction {
		order: usize,
		mixed: bool,
		numerator: Option<Node>,
	},
	/// Collecting the index, after the index-of-radical indicator.
	RadicalIndex {
		order: usize,
	},
	/// Collecting the radicand.
	Radical {
		order: usize,
		index: Option<Node>,
		/// Where the radical sign is.
		sign: Span,
	},
	/// Collecting a subscript or superscript of `base`. `sub` and `sup` hold
	/// a script the same base already has.
	Script {
		step: Step,
		base: Node,
		sub: Option<Node>,
		sup: Option<Node>,
	},
}

struct Frame {
	kind: FrameKind,
	/// The id of the node this frame will become.
	id: NodeId,
	/// Where that node begins.
	start: usize,
	/// Where the row being collected begins.
	content_start: usize,
	items: Vec<Node>,
	/// The last cells read added a letter to `items`.
	after_letter: bool,
	/// The last cells read gave a letter a numeric subscript without an
	/// indicator. A superscript that follows at once is simultaneous with it
	/// (Rule 14.11.1).
	after_numeric_subscript: bool,
}

impl Frame {
	fn new(kind: FrameKind, id: NodeId, start: usize, content_start: usize) -> Frame {
		Frame { kind, id, start, content_start, items: Vec::new(), after_letter: false, after_numeric_subscript: false }
	}

	fn is_script(&self) -> bool {
		matches!(self.kind, FrameKind::Script { .. })
	}
}

/// Why the level is being set.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Why {
	/// A level indicator in the braille. `operand_follows` is true if what
	/// comes straight after it can begin an operand.
	Indicator { operand_follows: bool },
	/// The space before a comparison sign (Rule 14.8.7), with any indicator
	/// that restates the sign's level.
	BeforeComparison,
	/// Some other space (Rule 14.8.3).
	Space,
}

struct Parser<'a> {
	text: &'a str,
	cells: Vec<(Option<Cell>, Span)>,
	sink: Sink<'a>,
	/// Never empty: the first frame is the root.
	stack: Vec<Frame>,
	context: Context,
}

impl<'a> Parser<'a> {
	fn cell(&self, i: usize) -> Option<Cell> {
		self.cells.get(i).and_then(|c| c.0)
	}

	fn ascii(&self, i: usize) -> Option<char> {
		self.cell(i).map(Cell::to_ascii)
	}

	/// True if the cells from `i` on spell `braille` (ASCII braille).
	fn at(&self, i: usize, braille: &str) -> bool {
		braille.chars().enumerate().all(|(k, c)| self.cell(i + k).is_some() && self.cell(i + k) == Cell::from_ascii(c))
	}

	fn is_digit(&self, i: usize) -> bool {
		self.cell(i).and_then(nem::cell_digit).is_some()
	}

	fn is_blank(&self, i: usize) -> bool {
		self.cell(i) == Some(Cell::BLANK)
	}

	fn offset(&self, i: usize) -> usize {
		self.cells.get(i).map_or(self.text.len(), |c| c.1.start)
	}

	/// The bytes of cells `i..j`.
	fn span(&self, i: usize, j: usize) -> Span {
		let start = self.offset(i);
		let end = if j > i { self.offset(j) } else { start };
		Span::new(start, end.max(start))
	}

	fn top(&mut self) -> &mut Frame {
		self.stack.last_mut().expect("the root frame is never popped")
	}

	fn push_item(&mut self, node: Node) {
		self.top().items.push(node);
	}

	/// The level in effect: the script frames on the stack, outermost first.
	fn level(&self) -> Vec<Step> {
		self.stack
			.iter()
			.filter_map(|f| match f.kind {
				FrameKind::Script { step, .. } => Some(step),
				_ => None,
			})
			.collect()
	}

	fn can_push(&self) -> bool {
		self.stack.len() <= self.sink.max_depth()
	}

	/// The longest sign of `table` spelled by the cells at `i`.
	fn sign_at(&self, i: usize, table: &'static [Sign]) -> Option<&'static Sign> {
		table.iter().filter(|s| self.at(i, s.braille)).max_by_key(|s| s.braille.len())
	}

	fn close_sign_at(&self, i: usize) -> bool {
		self.sign_at(i, GROUPING_SIGNS).is_some_and(|s| operator_class(s.print) == OperatorClass::Close)
	}

	/// True if nothing that could belong to the sign ending before `i`
	/// follows it: the input ends, or a space, a multipurpose indicator, or
	/// a right grouping sign comes next.
	fn sign_ends_at(&self, i: usize) -> bool {
		i >= self.cells.len() || self.is_blank(i) || self.cell(i) == Some(nem::DOT5) || self.close_sign_at(i)
	}

	/// The comparison sign at `i`, if the cells there are one in `context`.
	fn comparison_at(&self, i: usize, context: Context) -> Option<&'static Sign> {
		if !context.admits_comparison() {
			return None;
		}
		let sign = self.sign_at(i, COMPARISON_SIGNS)?;
		let end = i + sign.braille.len();
		if sign.print == sym::EQUALS {
			// Dots 4-6, 1-3 is also the Greek letter kappa.
			let kappa = match context {
				// An operand is due after a comparison sign and its space;
				// two comparison signs in a row are joined by a dot 5
				// instead (Rule 24.1.f).
				Context::ComparisonSpace => true,
				// With nothing before it, it is an equals sign only if it is
				// spaced like one and an operand follows.
				Context::Start | Context::Open => !self.stands_as_comparison(end),
				_ => false,
			};
			if kappa {
				return None;
			}
		}
		if sign.print == sym::GREATER || sign.print == sym::GREATER_EQUAL {
			// Dots 4-6, 2 also begins a numeral such as `.15`.
			if !self.sign_ends_at(end) {
				return None;
			}
			// A numeral after a left grouping sign has no numeric indicator
			// (Rule 3.3), so there the same cells are also the numeral
			// `.1`. As with kappa, they are a comparison sign only if they
			// are spaced like one and an operand follows.
			if sign.print == sym::GREATER && context == Context::Open && !self.stands_as_comparison(end) {
				return None;
			}
		}
		Some(sign)
	}

	/// True if a comparison sign that ends before `end` and has nothing
	/// before it is nevertheless written like one: a space and then an
	/// operand follow it, or a dot 5 joins it to another comparison sign.
	fn stands_as_comparison(&self, end: usize) -> bool {
		let mut after = end;
		while self.is_blank(after) {
			after += 1;
		}
		let operand_follows =
			after > end && after < self.cells.len() && self.sign_at(after, COMPARISON_SIGNS).is_none();
		let joined = self.cell(end) == Some(nem::DOT5) && self.sign_at(end + 1, COMPARISON_SIGNS).is_some();
		operand_follows || joined
	}

	/// Reads whatever begins at cell `i` and returns the index after it.
	fn step(&mut self, i: usize, after_letter: bool, after_numeric_subscript: bool) -> usize {
		let Some(cell) = self.cell(i) else { return self.invalid(i) };
		if cell == Cell::BLANK {
			return self.space(i);
		}
		if let Some(sign) = self.comparison_at(i, self.context) {
			return self.comparison(i, sign);
		}
		if let Some(next) = self.diagonal_fraction_line(i) {
			return next;
		}
		if self.ascii(i) == Some('-') && self.ascii(i + 1) == Some('-') {
			// Two minus signs in a row have a dot 5 between them (Rule
			// 20.6), so hyphens that touch are a dash.
			let mut j = i;
			while self.ascii(j) == Some('-') {
				j += 1;
			}
			let message = "a dash is not supported".to_string();
			return self.unknown(i, j, DiagnosticCode::UnsupportedConstruct, message);
		}
		if let Some(sign) = self.sign_at(i, OPERATION_SIGNS) {
			return self.operation(i, sign);
		}
		if let Some(sign) = self.sign_at(i, GROUPING_SIGNS) {
			return if operator_class(sign.print) == OperatorClass::Open {
				self.open_group(i, sign)
			} else {
				self.close_group(i, sign)
			};
		}
		match cell.to_ascii() {
			'#' => self.numeric_indicator_or_fraction_close(i),
			'0'..='9' => self.number(i, after_letter),
			'.' => self.dots_46(i, after_letter),
			',' => self.dot_6(i),
			'"' => self.dot_5(i),
			'^' | ';' => self.level_or_letter_indicator(i, after_numeric_subscript),
			'?' => self.open_fraction(i, i + 1, 0, false),
			'/' => self.fraction_line(i, i + 1, 0),
			'>' => self.radical_sign(i, i + 1, 0),
			'<' => self.open_index(i, i + 1, 0),
			']' => self.terminate_radical(i, i + 1, 0),
			'_' => match self.ascii(i + 1) {
				// Rule 13.4: the mixed-number fraction indicators.
				Some('?') => self.open_fraction(i, i + 2, 0, true),
				Some('#') => self.close_fraction(i, i + 2, 0, true),
				_ => self.prefix_cell(i, "dots 4-5-6"),
			},
			'%' if self.modifier_end(i).is_some() => {
				let end = self.modifier_end(i).unwrap_or(i + 1);
				self.modifier(i, end)
			}
			'@' => self.prefix_cell(i, "dot 4"),
			c @ 'A'..='Z' => self.letter(i, i + 1, c.to_ascii_lowercase(), "letter"),
			_ => self.unknown(
				i,
				i + 1,
				DiagnosticCode::UnsupportedConstruct,
				format!("the cell {} is not supported here", describe(cell)),
			),
		}
	}

	// ----- leaves -----

	fn letter(&mut self, i: usize, j: usize, letter: char, label: &'static str) -> usize {
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Identifier(letter.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, label);
		self.push_item(node);
		self.top().after_letter = true;
		self.context = Context::Other;
		j
	}

	fn number(&mut self, i: usize, after_letter: bool) -> usize {
		let mut text = String::new();
		let mut j = i;
		loop {
			if let Some(digit) = self.cell(j).and_then(nem::cell_digit) {
				text.push(digit);
				j += 1;
			} else if self.cell(j) == Some(nem::DOTS46) && !text.contains('.') {
				// A decimal point belongs to the numeral if a digit follows
				// (Rule 3.2). At the end of a numeral it is followed by a
				// space, by nothing, or by the multipurpose indicator
				// (Rule 24.1.g); before any other cell, dots 4-6 begins
				// the next sign.
				let trailing = !text.is_empty()
					&& (j + 1 >= self.cells.len() || self.is_blank(j + 1) || self.cell(j + 1) == Some(nem::DOT5));
				if !self.is_digit(j + 1) && !trailing {
					break;
				}
				text.push('.');
				j += 1;
			} else {
				break;
			}
		}
		if j == i {
			// Not reachable from `step`, which only calls this at a digit or
			// at a decimal point before a digit.
			return self.unknown(
				i,
				i + 1,
				DiagnosticCode::UnexpectedToken,
				"this cell does not begin a numeral".to_string(),
			);
		}
		let span = self.span(i, j);
		let number = self.sink.node(NodeKind::Number(text), span);
		for k in i..j {
			let label = if self.cell(k) == Some(nem::DOTS46) { "decimal point" } else { "digit" };
			self.sink.seg(self.span(k, k + 1), number.id, Part::Char((k - i) as u32), label);
		}

		// Rule 14.6: a numeral directly after a letter on the baseline is
		// that letter's subscript, written without the subscript indicator.
		let depth = self.stack.len() - 1;
		let base_fits =
			self.stack.last().and_then(|frame| frame.items.last()).is_some_and(|base| self.sink.can_wrap(base, depth));
		if after_letter
			&& self.level().is_empty()
			&& base_fits
			&& let Some(base) = self.top().items.pop()
		{
			let whole = Span::new(self.sink.span(base.id).start, span.end);
			let sub = self.sink.node(NodeKind::Row(vec![number]), span);
			let kind = NodeKind::Scripts { base: Box::new(base), sub: Some(Box::new(sub)), sup: None };
			let scripts = self.sink.node(kind, whole);
			self.push_item(scripts);
			self.top().after_numeric_subscript = true;
			self.context = Context::Other;
			return j;
		}

		if self.context.wants_numeric_indicator() {
			self.sink.diag(
				DiagnosticCode::MissingIndicator,
				span,
				"a numeral at the start or after a space takes the numeric indicator (Nemeth Rule 3.3.1)",
			);
		}
		// Dots 4-6, 2 right after a left grouping sign, with nothing joined
		// to it, is the numeral `.1` and also the sign "greater than".
		let lone_point_one = self.context == Context::Open
			&& j == i + 2
			&& self.cell(i) == Some(nem::DOTS46)
			&& self.sign_at(i, COMPARISON_SIGNS).is_some_and(|sign| sign.print == sym::GREATER)
			&& (j >= self.cells.len() || self.close_sign_at(j));
		if lone_point_one {
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as the numeral .1")
					.with_node(number.id)
					.with_alternatives(&["a greater-than sign with nothing before it"]),
			);
		}
		self.push_item(number);
		self.context = Context::Other;
		j
	}

	fn operation(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, sign.name);
		self.push_item(node);
		let leading = sign.print == sym::MINUS
			&& matches!(self.context, Context::Start | Context::Space | Context::ComparisonSpace);
		self.context = if leading { Context::LeadingMinus } else { Context::Other };
		j
	}

	fn comparison(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, sign.name);
		if sign.print == sym::EQUALS && !self.sign_ends_at(j) {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					span,
					"read as an equals sign, although no space follows it (Nemeth Rule 21.13)",
				)
				.with_node(node.id)
				.with_alternatives(&["the Greek letter kappa"]),
			);
		}
		self.push_item(node);
		self.context = Context::Comparison;
		j
	}

	/// Cells that are not braille cells at all, taken together.
	fn invalid(&mut self, i: usize) -> usize {
		let mut j = i;
		while j < self.cells.len() && self.cells[j].0.is_none() {
			j += 1;
		}
		let span = self.span(i, j);
		let message = format!("{:?} is not six-dot braille", &self.text[span.start..span.end]);
		self.unknown(i, j, DiagnosticCode::InvalidCharacter, message)
	}

	fn unknown(&mut self, i: usize, j: usize, code: DiagnosticCode, message: String) -> usize {
		let span = self.span(i, j);
		let text = self.text[span.start..span.end].to_string();
		let node = self.sink.node(NodeKind::Unknown { notation: Notation::Nemeth, text }, span);
		self.sink.seg(span, node.id, Part::Atom, "unrecognized");
		self.sink.diag_full(Diagnostic::new(code, span, message).with_node(node.id));
		self.push_item(node);
		self.context = Context::Unknown;
		j
	}

	/// A cell that only ever begins a longer sign, where none of the signs
	/// this crate knows follows.
	fn prefix_cell(&mut self, i: usize, name: &str) -> usize {
		if i + 1 >= self.cells.len() {
			let message = format!("{name} begins a sign that is not finished yet");
			self.unknown(i, i + 1, DiagnosticCode::PartialToken, message)
		} else {
			let message = format!("{name} begins a sign here that is not supported");
			self.unknown(i, i + 1, DiagnosticCode::UnsupportedConstruct, message)
		}
	}

	fn too_deep(&mut self, i: usize, j: usize) -> usize {
		self.unknown(i, j, DiagnosticCode::NestingTooDeep, "this is nested too deeply to be read".to_string())
	}

	// ----- spaces and levels -----

	fn space(&mut self, i: usize) -> usize {
		let mut j = i;
		while self.is_blank(j) {
			j += 1;
		}
		let span = self.span(i, j);
		let owner = self.top().id;
		self.sink.seg(span, owner, Part::Extra, "space");

		if j >= self.cells.len() || self.context == Context::Start {
			// Spaces around the whole expression mean nothing.
			if self.context == Context::Comparison {
				self.context = Context::ComparisonSpace;
			}
			return j;
		}
		if matches!(self.context, Context::Comparison | Context::Joined) {
			// Rule 14.8.7: the space after a comparison sign leaves the
			// level as it is.
			self.context = Context::ComparisonSpace;
			return j;
		}

		// Rule 14.8.7: a space followed by a comparison sign returns to the
		// baseline. A sign that is itself in a script has its level
		// restated between the space and the sign.
		let mut k = j;
		let mut target = Vec::new();
		while let Some(step) = self.level_step(k) {
			target.push(step);
			k += 1;
		}
		if self.comparison_at(k, Context::Space).is_some() {
			self.set_level(&target, self.span(j, k), Why::BeforeComparison, false);
			self.context = Context::Space;
			return k;
		}

		// Rule 14.8.3: any other space also returns to the baseline. What it
		// separates is beyond this crate.
		self.sink.diag(
			DiagnosticCode::SignificantSpace,
			span,
			"only the spaces around comparison signs are understood; this one was passed over",
		);
		self.set_level(&[], Span::empty(span.end), Why::Space, false);
		self.context = Context::Space;
		j
	}

	fn level_step(&self, i: usize) -> Option<Step> {
		match self.cell(i) {
			Some(c) if c == nem::SUPERSCRIPT => Some(Step::Sup),
			Some(c) if c == nem::SUBSCRIPT => Some(Step::Sub),
			_ => None,
		}
	}

	fn level_or_letter_indicator(&mut self, i: usize, after_numeric_subscript: bool) -> usize {
		// Rule 6.3: the English-letter indicator. It comes before the
		// capitalization indicator.
		let letter_position =
			matches!(self.context, Context::Start | Context::Space | Context::ComparisonSpace | Context::Open);
		if self.cell(i) == Some(nem::SUBSCRIPT) && letter_position {
			let letter = if self.cell(i + 1) == Some(nem::DOT6) { i + 2 } else { i + 1 };
			// A single letter is followed by a space or by punctuation. If
			// the level changes straight after the letter, this cell is a
			// subscript indicator with nothing before it: a left subscript
			// (Rule 14.5).
			let single = !matches!(self.cell(letter + 1), Some(nem::SUPERSCRIPT | nem::SUBSCRIPT | nem::DOT5));
			if single && self.cell(letter).and_then(nem::cell_letter).is_some() {
				let owner = self.top().id;
				self.sink.seg(self.span(i, i + 1), owner, Part::Extra, "English-letter indicator");
				return i + 1;
			}
		}

		let mut j = i;
		let mut target = Vec::new();
		while let Some(step) = self.level_step(j) {
			target.push(step);
			j += 1;
		}
		let why = Why::Indicator { operand_follows: self.operand_follows(j) };
		self.set_level(&target, self.span(i, j), why, after_numeric_subscript);
		self.context = Context::Other;
		j
	}

	/// True if the cell at `i` can begin an operand: it is not the end, a
	/// space, a sign of operation or comparison, or something that closes or
	/// divides a construct.
	fn operand_follows(&self, i: usize) -> bool {
		let Some(c) = self.ascii(i) else { return false };
		if self.is_blank(i)
			|| self.sign_at(i, OPERATION_SIGNS).is_some()
			|| self.sign_at(i, COMPARISON_SIGNS).is_some()
			|| self.sign_at(i, GROUPING_SIGNS).is_some_and(|s| operator_class(s.print) == OperatorClass::Close)
		{
			return false;
		}
		match c {
			'/' | '#' | ']' | '"' | '^' | ';' => false,
			// Complex fraction lines and closing indicators, and the
			// terminator of a nested radical.
			',' | '.' | '_' => {
				let mut j = i;
				while matches!(self.ascii(j), Some(',' | '.' | '_')) {
					j += 1;
				}
				!matches!(self.ascii(j), Some('/' | '#' | ']') | None)
			}
			_ => true,
		}
	}

	fn dot_5(&mut self, i: usize) -> usize {
		let span = self.span(i, i + 1);
		// Rule 24.1.f: two comparison signs printed side by side are joined
		// by the multipurpose indicator.
		if self.context == Context::Comparison && self.comparison_at(i + 1, Context::Joined).is_some() {
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, "multipurpose indicator");
			self.context = Context::Joined;
			return i + 1;
		}
		// Otherwise it is the baseline indicator (Rule 14), or, when the
		// baseline is already in effect, the multipurpose indicator
		// (Rule 24), which only keeps its neighbours apart.
		let why = Why::Indicator { operand_follows: self.operand_follows(i + 1) };
		self.set_level(&[], span, why, false);
		self.context = Context::Other;
		i + 1
	}

	/// Makes `target` the level in effect. `span` is the indicator that says
	/// so, if there is one. `continues_scripts` is true if the item just
	/// read can still take a simultaneous script.
	fn set_level(&mut self, target: &[Step], span: Span, why: Why, continues_scripts: bool) {
		// Leave everything that is not at, or on the way to, the new level.
		let mut left_script = false;
		let mut left_any = false;
		while !target.starts_with(&self.level()) {
			let is_script = self.top().is_script();
			if !is_script {
				// The level of a construct is the level of its opening
				// indicator. Leaving that level leaves the construct.
				self.sink.diag(
					DiagnosticCode::MisplacedIndicator,
					span,
					"the level changes to one outside a construct that is still open; the construct was ended here",
				);
			}
			// Rule 14.11.2 writes a script that is displaced to the right of
			// the scripts before it as `a^n";m`. Rule 14.5 writes a left
			// script of what comes next the same way, `p^b";c"x`. Only the
			// print can say which one this is.
			let displaced =
				matches!(&self.top().kind, FrameKind::Script { base: Node { kind: NodeKind::Scripts { .. }, .. }, .. });
			if displaced && why == (Why::Indicator { operand_follows: true }) {
				let frame = self.top();
				let (id, start) = (frame.id, frame.content_start);
				self.sink.diag_full(
					Diagnostic::new(
						DiagnosticCode::AmbiguousSymbol,
						Span::new(start.min(span.start), span.start),
						"read as a superscript or subscript placed after the scripts before it (Nemeth Rule 14.11.2)",
					)
					.with_node(id)
					.with_alternatives(&[
						"a left superscript or subscript of what follows (Nemeth Rule 14.5), which is not supported",
					]),
				);
			}
			self.pop_open(span.start);
			left_script = is_script;
			left_any = true;
		}

		let reached = self.level().len();
		if reached == target.len() {
			let label = match (target.is_empty(), left_any) {
				(true, true) => "baseline indicator",
				(true, false) => "multipurpose indicator",
				(false, _) => "level indicator",
			};
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, label);
			if !left_any && !target.is_empty() && matches!(why, Why::Indicator { .. }) {
				self.sink.diag(DiagnosticCode::MisplacedIndicator, span, "this level is already in effect");
			}
			return;
		}

		for (k, &step) in target[reached..].iter().enumerate() {
			let simultaneous = k == 0 && (left_script || continues_scripts);
			if !self.push_script(step, simultaneous, span) {
				let owner = self.top().id;
				self.sink.seg(span, owner, Part::Extra, "level indicator");
				self.sink.diag(
					DiagnosticCode::NestingTooDeep,
					span,
					"scripts are nested too deeply; this indicator was passed over",
				);
				return;
			}
		}
		let slot = if target.last() == Some(&Step::Sub) { Slot::Subscript } else { Slot::Superscript };
		let label = if slot == Slot::Subscript { "subscript indicator" } else { "superscript indicator" };
		let owner = self.top().id;
		self.sink.seg(span, owner, Part::Before(slot), label);
	}

	/// Begins a script on the last item of the innermost frame. Returns
	/// false, having done nothing, if that would nest too deeply.
	fn push_script(&mut self, step: Step, simultaneous: bool, span: Span) -> bool {
		if !self.can_push() {
			return false;
		}
		let depth = self.stack.len() - 1;
		let last_is_scripts = matches!(self.top().items.last(), Some(Node { kind: NodeKind::Scripts { .. }, .. }));

		// Rule 14.11.1: a subscript and a superscript written one straight
		// after the other belong to the same base.
		if simultaneous && last_is_scripts {
			let free = match self.top().items.last() {
				Some(Node { kind: NodeKind::Scripts { sub, sup, .. }, .. }) => match step {
					Step::Sub => sub.is_none(),
					Step::Sup => sup.is_none(),
				},
				_ => false,
			};
			if free {
				if let Some(Node { id, kind: NodeKind::Scripts { base, sub, sup } }) = self.top().items.pop() {
					if step == Step::Sub {
						self.sink.diag(
							DiagnosticCode::MisplacedIndicator,
							span,
							"when a subscript and a superscript belong to the same base, the subscript is written first \
							 (Nemeth Rule 14.11.1)",
						);
					}
					let start = self.sink.span(id).start;
					let kind = FrameKind::Script { step, base: *base, sub: sub.map(|n| *n), sup: sup.map(|n| *n) };
					self.stack.push(Frame::new(kind, id, start, span.end));
					return true;
				}
			} else {
				let which = if step == Step::Sub { "subscript" } else { "superscript" };
				self.sink.diag(DiagnosticCode::DoubleScript, span, format!("the base already has a {which}"));
			}
		}

		// Rule 14.5: a script keeps its place beside the sign it belongs to.
		// With nothing before it, or only a sign of operation or comparison,
		// it belongs to what follows: it is a left superscript or subscript.
		let after_sign = matches!(
			self.top().items.last(),
			Some(Node { kind: NodeKind::Operator(op), .. })
				if matches!(operator_class(op), OperatorClass::Sign | OperatorClass::Operation | OperatorClass::Comparison)
		);
		if after_sign || self.top().items.is_empty() {
			self.sink.diag(
				DiagnosticCode::UnsupportedConstruct,
				span,
				"a superscript or subscript with nothing before it to attach to is a left superscript or subscript \
				 (Nemeth Rule 14.5), which is not supported; it is kept as a script without a base",
			);
			let base = self.sink.empty_row(span.start);
			let id = self.sink.fresh();
			let kind = FrameKind::Script { step, base, sub: None, sup: None };
			self.stack.push(Frame::new(kind, id, span.start, span.end));
			return true;
		}
		let base = match self.top().items.pop() {
			Some(item) if self.sink.can_wrap(&item, depth) => item,
			Some(item) => {
				self.push_item(item);
				self.sink.diag(
					DiagnosticCode::NestingTooDeep,
					span,
					"scripts are stacked too deeply; this one was read as having no base",
				);
				self.sink.empty_row(span.start)
			}
			None => self.sink.empty_row(span.start),
		};
		let start = self.sink.span(base.id).start;
		let id = self.sink.fresh();
		self.stack.push(Frame::new(FrameKind::Script { step, base, sub: None, sup: None }, id, start, span.end));
		true
	}

	// ----- building nodes from frames -----

	/// Turns a finished frame into its node. The row being collected ends at
	/// `content_end`, and the node at `end`.
	fn build(
		&mut self,
		frame: Frame,
		content_end: usize,
		end: usize,
		close: Option<&'static Sign>,
		closed: bool,
	) -> Node {
		let content_end = content_end.max(frame.content_start);
		let row = self.sink.node(NodeKind::Row(frame.items), Span::new(frame.content_start, content_end));
		let kind = match frame.kind {
			FrameKind::Root => return row,
			FrameKind::Group { open } => NodeKind::Group {
				open: open.print.to_string(),
				body: Box::new(row),
				close: close.map(|c| c.print.to_string()),
			},
			FrameKind::Fraction { numerator: None, .. } if closed => {
				// Closed with no fraction line: an empty denominator.
				let denominator = self.sink.empty_row(content_end);
				NodeKind::Fraction { numerator: Box::new(row), denominator: Some(Box::new(denominator)), closed: true }
			}
			FrameKind::Fraction { numerator: None, .. } => {
				NodeKind::Fraction { numerator: Box::new(row), denominator: None, closed: false }
			}
			FrameKind::Fraction { numerator: Some(numerator), .. } => {
				NodeKind::Fraction { numerator: Box::new(numerator), denominator: Some(Box::new(row)), closed }
			}
			FrameKind::RadicalIndex { .. } => {
				let radicand = self.sink.empty_row(content_end);
				NodeKind::Radical { index: Some(Box::new(row)), radicand: Box::new(radicand), closed }
			}
			FrameKind::Radical { index, .. } => {
				NodeKind::Radical { index: index.map(Box::new), radicand: Box::new(row), closed }
			}
			FrameKind::Script { step, base, sub, sup } => {
				let (sub, sup) = match step {
					Step::Sub => (Some(row), sup),
					Step::Sup => (sub, Some(row)),
				};
				NodeKind::Scripts { base: Box::new(base), sub: sub.map(Box::new), sup: sup.map(Box::new) }
			}
		};
		self.sink.node_with(frame.id, kind, Span::new(frame.start, end.max(frame.start)))
	}

	/// Ends the innermost frame at `end` without a closing sign: a script
	/// ending in the ordinary way, or a construct left open.
	fn pop_open(&mut self, end: usize) {
		if self.stack.len() <= 1 {
			return;
		}
		let Some(frame) = self.stack.pop() else { return };
		if let FrameKind::Radical { sign, .. } = frame.kind {
			// Rule 16.1.2: a radical sign without a vinculum takes no
			// termination indicator, so this braille has a second reading.
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					sign,
					"read as a radical whose termination indicator is still to come",
				)
				.with_node(frame.id)
				.with_alternatives(&[
					"a radical sign with no vinculum, which takes no termination indicator (Nemeth Rule 16.1.2)",
				]),
			);
		}
		let node = self.build(frame, end, end, None, false);
		self.push_item(node);
	}

	/// Ends every frame above `index`, for a closing sign at `closer` that
	/// belongs to the frame at `index`.
	fn unwind_to(&mut self, index: usize, closer: Span) {
		let mut left_script = false;
		while self.stack.len() > index + 1 {
			left_script |= self.top().is_script();
			self.pop_open(closer.start);
		}
		if left_script {
			self.sink.diag(
				DiagnosticCode::MissingIndicator,
				closer,
				"a closing sign is written at the level of its opening sign, so a level indicator is needed before \
				 this one (Nemeth Rule 14.9.1)",
			);
		}
	}

	fn finish(mut self) -> Parsed {
		let end = self.text.len();
		while self.stack.len() > 1 {
			self.pop_open(end);
		}
		let root = match self.stack.pop() {
			Some(frame) => {
				let id = frame.id;
				self.sink.node_with(id, NodeKind::Row(frame.items), Span::new(0, end))
			}
			None => self.sink.node(NodeKind::Row(Vec::new()), Span::new(0, end)),
		};
		self.sink.finish(root)
	}

	// ----- grouping -----

	fn open_group(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		if !self.can_push() {
			return self.too_deep(i, j);
		}
		let span = self.span(i, j);
		let id = self.sink.fresh();
		self.sink.seg(span, id, Part::Open, sign.name);
		self.stack.push(Frame::new(FrameKind::Group { open: sign }, id, span.start, span.end));
		self.context = Context::Open;
		j
	}

	fn close_group(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		let span = self.span(i, j);
		// Any right grouping sign closes the nearest open group; `[0, 1)` is
		// legitimate notation.
		match self.stack.iter().rposition(|f| matches!(f.kind, FrameKind::Group { .. })) {
			Some(index) => {
				self.unwind_to(index, span);
				if let Some(frame) = self.stack.pop() {
					self.sink.seg(span, frame.id, Part::Close, sign.name);
					let node = self.build(frame, span.start, span.end, Some(sign), true);
					self.push_item(node);
				}
			}
			None => {
				// Rule 19.1.2: unbalanced grouping signs are kept.
				let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), span);
				self.sink.seg(span, node.id, Part::Atom, sign.name);
				let message = format!("this {} closes nothing", sign.name);
				self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnmatchedClose, span, message).with_node(node.id));
				self.push_item(node);
			}
		}
		self.context = Context::Other;
		j
	}

	// ----- fractions (Rule 13) -----

	fn open_fraction(&mut self, i: usize, j: usize, order: usize, mixed: bool) -> usize {
		if !self.can_push() {
			return self.too_deep(i, j);
		}
		let span = self.span(i, j);
		if mixed {
			let after_whole_number = matches!(
				self.top().items.last(),
				Some(Node { kind: NodeKind::Number(t), .. }) if t.bytes().all(|b| b.is_ascii_digit())
			);
			if !after_whole_number {
				self.sink.diag(
					DiagnosticCode::MisplacedIndicator,
					span,
					"the mixed-number fraction indicator is used only after a whole number (Nemeth Rule 13.4)",
				);
			}
		}
		let id = self.sink.fresh();
		self.sink.seg(span, id, Part::Open, "opening fraction indicator");
		self.stack.push(Frame::new(FrameKind::Fraction { order, mixed, numerator: None }, id, span.start, span.end));
		self.context = Context::Other;
		j
	}

	fn fraction_line(&mut self, i: usize, j: usize, order: usize) -> usize {
		let span = self.span(i, j);
		let awaiting = |f: &Frame, exact: bool| matches!(f.kind, FrameKind::Fraction { order: o, numerator: None, .. } if !exact || o == order);
		let exact = self.stack.iter().rposition(|f| awaiting(f, true));
		let Some(index) = exact.or_else(|| self.stack.iter().rposition(|f| awaiting(f, false))) else {
			let message = "a fraction line with no fraction open that still lacks one".to_string();
			return self.unknown(i, j, DiagnosticCode::UnexpectedToken, message);
		};
		self.unwind_to(index, span);
		if exact.is_none() {
			self.sink.diag(
				DiagnosticCode::MisplacedIndicator,
				span,
				"this fraction line does not match the opening fraction indicator (Nemeth Rule 13.6)",
			);
		}
		let frame = self.stack.last_mut().expect("the root frame is never popped");
		let items = std::mem::take(&mut frame.items);
		let row_span = Span::new(frame.content_start, span.start.max(frame.content_start));
		let id = frame.id;
		frame.content_start = span.end;
		let row = self.sink.node(NodeKind::Row(items), row_span);
		if let FrameKind::Fraction { numerator, .. } = &mut self.top().kind {
			*numerator = Some(row);
		}
		self.sink.seg(span, id, Part::Before(Slot::Denominator), "fraction line");
		self.context = Context::Other;
		j
	}

	/// Rule 13.2.2: fraction indicators also enclose a fraction that print
	/// shows with a diagonal line when its parts are raised and lowered or
	/// set small. The line is then `_/`, with one dot 6 before it for each
	/// order of complexity (the list of fraction lines at the head of Rule
	/// 13).
	///
	/// That reading applies only directly inside fraction indicators that
	/// still lack their line. Anywhere else, `_/` is a slash between two
	/// expressions on the same level (Rule 13.3.2), as in Example 13-25,
	/// where the slashes inside a complex fraction are not its line.
	///
	/// The tree has one kind of fraction, so the line is read as a
	/// horizontal one and the loss is reported.
	fn diagonal_fraction_line(&mut self, i: usize) -> Option<usize> {
		let mut j = i;
		while self.cell(j) == Some(nem::DOT6) {
			j += 1;
		}
		let order = j - i;
		if self.cell(j) != Some(nem::DOTS456) || self.cell(j + 1) != Some(nem::FRACTION_LINE) {
			return None;
		}
		let awaiting =
			matches!(self.stack.last()?.kind, FrameKind::Fraction { order: o, numerator: None, .. } if o == order);
		if !awaiting {
			return None;
		}
		let span = self.span(i, j + 2);
		let next = self.fraction_line(i, j + 2, order);
		self.sink.diag(
			DiagnosticCode::UnsupportedConstruct,
			span,
			"a diagonal fraction line inside fraction indicators (Nemeth Rule 13.2.2) is read as a horizontal one; the difference is not kept",
		);
		Some(next)
	}

	fn close_fraction(&mut self, i: usize, j: usize, order: usize, mixed: bool) -> usize {
		let span = self.span(i, j);
		let exact = self.stack.iter().rposition(
			|f| matches!(f.kind, FrameKind::Fraction { order: o, mixed: m, .. } if o == order && m == mixed),
		);
		let any = || self.stack.iter().rposition(|f| matches!(f.kind, FrameKind::Fraction { .. }));
		let Some(index) = exact.or_else(any) else {
			let message = "a closing fraction indicator with no fraction open".to_string();
			return self.unknown(i, j, DiagnosticCode::UnmatchedClose, message);
		};
		self.unwind_to(index, span);
		if exact.is_none() {
			self.sink.diag(
				DiagnosticCode::MisplacedIndicator,
				span,
				"this closing fraction indicator does not match the opening one (Nemeth Rule 13)",
			);
		}
		if let Some(frame) = self.stack.pop() {
			if matches!(frame.kind, FrameKind::Fraction { numerator: None, .. }) {
				self.sink.diag(
					DiagnosticCode::UnexpectedToken,
					span,
					"the fraction is closed before its fraction line",
				);
			}
			self.sink.seg(span, frame.id, Part::Close, "closing fraction indicator");
			let node = self.build(frame, span.start, span.end, None, true);
			self.push_item(node);
		}
		self.context = Context::Other;
		j
	}

	fn numeric_indicator_or_fraction_close(&mut self, i: usize) -> usize {
		let numeral_follows = self.is_digit(i + 1) || (self.cell(i + 1) == Some(nem::DOTS46) && self.is_digit(i + 2));
		let span = self.span(i, i + 1);
		if self.context.wants_numeric_indicator() || (self.context == Context::Unknown && numeral_follows) {
			// Rule 3.3.1.
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, "numeric indicator");
			if i + 1 >= self.cells.len() {
				self.sink.diag(DiagnosticCode::PartialToken, span, "a numeric indicator with no numeral after it yet");
			} else if self.cell(i + 1).and_then(nem::cell_letter).is_some() {
				self.sink.diag(
					DiagnosticCode::UnsupportedConstruct,
					span,
					"a numeric indicator before a letter begins a numeral that uses letters as digits (Nemeth Rule \
					 3.6), which is not supported; the letters are read as letters",
				);
			} else if !numeral_follows {
				self.sink.diag(
					DiagnosticCode::MisplacedIndicator,
					span,
					"a numeric indicator that is not followed by a numeral",
				);
			}
			self.context = Context::Numeric;
			return i + 1;
		}
		let fraction_open = self.stack.iter().any(|f| matches!(f.kind, FrameKind::Fraction { .. }));
		if fraction_open && !(numeral_follows && self.context == Context::Open) {
			return self.close_fraction(i, i + 1, 0, false);
		}
		if numeral_follows {
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, "numeric indicator");
			self.sink.diag(
				DiagnosticCode::MisplacedIndicator,
				span,
				"the numeric indicator is not used after a sign, a letter, or an indicator (Nemeth Rule 3.4.1)",
			);
			self.context = Context::Numeric;
			return i + 1;
		}
		let message = "a closing fraction indicator with no fraction open".to_string();
		self.unknown(i, i + 1, DiagnosticCode::UnmatchedClose, message)
	}

	// ----- radicals (Rule 16) -----

	/// Rule 16.3: a radical inside `n` others takes `n` order-of-radical
	/// indicators.
	fn check_radical_order(&mut self, order: usize, span: Span) {
		let expected = self
			.stack
			.iter()
			.filter(|f| matches!(f.kind, FrameKind::Radical { .. } | FrameKind::RadicalIndex { .. }))
			.count();
		if order != expected {
			self.sink.diag(
				DiagnosticCode::MisplacedIndicator,
				span,
				format!(
					"a radical nested this deeply takes {expected} order-of-radical indicator(s), not {order} \
					 (Nemeth Rule 16.3)"
				),
			);
		}
	}

	fn radical_sign(&mut self, i: usize, j: usize, order: usize) -> usize {
		let span = self.span(i, j);
		// Rule 16.2, 16.3: the radical sign that follows an index carries no
		// order-of-radical indicators of its own.
		let index = self.stack.iter().rposition(|f| matches!(f.kind, FrameKind::RadicalIndex { .. }));
		if let (0, Some(index)) = (order, index) {
			self.unwind_to(index, span);
			let frame = self.stack.last_mut().expect("the root frame is never popped");
			let items = std::mem::take(&mut frame.items);
			let row_span = Span::new(frame.content_start, span.start.max(frame.content_start));
			let id = frame.id;
			frame.content_start = span.end;
			let row = self.sink.node(NodeKind::Row(items), row_span);
			let frame = self.top();
			if let FrameKind::RadicalIndex { order } = frame.kind {
				frame.kind = FrameKind::Radical { order, index: Some(row), sign: span };
			}
			self.sink.seg(span, id, Part::Before(Slot::Radicand), "radical sign");
			self.context = Context::Other;
			return j;
		}
		if !self.can_push() {
			return self.too_deep(i, j);
		}
		self.check_radical_order(order, span);
		let id = self.sink.fresh();
		self.sink.seg(span, id, Part::Open, "radical sign");
		self.stack.push(Frame::new(FrameKind::Radical { order, index: None, sign: span }, id, span.start, span.end));
		self.context = Context::Other;
		j
	}

	/// Rule 15 writes an expression with something printed over or under
	/// it as: multipurpose indicator, the expression, a directly-over or
	/// directly-under indicator, the modifier, termination indicator. The
	/// directly-over indicator is the cell that also opens the index of a
	/// radical. The two are told apart by what comes first after it: a
	/// radical sign, or the termination indicator.
	///
	/// Returns the cell after the termination indicator if the indicator at
	/// `i` begins a modifier.
	fn modifier_end(&self, i: usize) -> Option<usize> {
		let mut j = i + 1;
		loop {
			match self.cell(j)? {
				nem::RADICAL => return None,
				nem::TERMINATION => return Some(j + 1),
				_ => j += 1,
			}
		}
	}

	fn modifier(&mut self, i: usize, end: usize) -> usize {
		let message = "something printed over or under an expression (Nemeth Rule 15) is not supported".to_string();
		self.unknown(i, end, DiagnosticCode::UnsupportedConstruct, message)
	}

	fn open_index(&mut self, i: usize, j: usize, order: usize) -> usize {
		if let Some(end) = self.modifier_end(j - 1) {
			return self.modifier(i, end);
		}
		if !self.can_push() {
			return self.too_deep(i, j);
		}
		let span = self.span(i, j);
		self.check_radical_order(order, span);
		let id = self.sink.fresh();
		self.sink.seg(span, id, Part::Open, "index-of-radical indicator");
		self.stack.push(Frame::new(FrameKind::RadicalIndex { order }, id, span.start, span.end));
		self.context = Context::Other;
		j
	}

	fn terminate_radical(&mut self, i: usize, j: usize, order: usize) -> usize {
		let span = self.span(i, j);
		let is_radical = |f: &Frame, exact: bool| match f.kind {
			FrameKind::Radical { order: o, .. } | FrameKind::RadicalIndex { order: o } => !exact || o == order,
			_ => false,
		};
		let exact = self.stack.iter().rposition(|f| is_radical(f, true));
		let Some(index) = exact.or_else(|| self.stack.iter().rposition(|f| is_radical(f, false))) else {
			let message = "a termination indicator with no radical open".to_string();
			return self.unknown(i, j, DiagnosticCode::UnmatchedClose, message);
		};
		self.unwind_to(index, span);
		if exact.is_none() {
			self.sink.diag(
				DiagnosticCode::MisplacedIndicator,
				span,
				"this termination indicator does not carry the same order-of-radical indicators as its radical \
				 (Nemeth Rule 16.3)",
			);
		}
		if let Some(frame) = self.stack.pop() {
			if matches!(frame.kind, FrameKind::RadicalIndex { .. }) {
				self.sink.diag(
					DiagnosticCode::UnexpectedToken,
					span,
					"the radical is terminated before its radical sign",
				);
			}
			self.sink.seg(span, frame.id, Part::Close, "termination indicator");
			let node = self.build(frame, span.start, span.end, None, true);
			self.push_item(node);
		}
		self.context = Context::Other;
		j
	}

	// ----- cells with several uses -----

	/// Dots 4-6: decimal point, Greek-letter indicator, or order-of-radical
	/// indicator. (Its uses in `÷`, the braces, and the comparison signs
	/// were tried before this is called.)
	fn dots_46(&mut self, i: usize, after_letter: bool) -> usize {
		if self.is_digit(i + 1) {
			return self.number(i, after_letter);
		}
		// Rule 16.3.
		let mut j = i;
		while self.cell(j) == Some(nem::DOTS46) {
			j += 1;
		}
		match self.ascii(j) {
			Some('>') => return self.radical_sign(i, j + 1, j - i),
			Some('<') => return self.open_index(i, j + 1, j - i),
			Some(']') => return self.terminate_radical(i, j + 1, j - i),
			_ => {}
		}
		// Rule 6.2: the Greek-letter indicator, then the capitalization
		// indicator if the letter is a capital.
		let capital = self.cell(i + 1) == Some(nem::DOT6);
		let at = if capital { i + 2 } else { i + 1 };
		if let Some(letter) = self.cell(at).and_then(|c| nem::cell_greek(c, capital)) {
			let lone_kappa = letter == 'κ'
				&& matches!(self.context, Context::Start | Context::Open)
				&& self.sign_ends_at(at + 1)
				&& !self.is_blank(at + 1);
			let next = self.letter(i, at + 1, letter, "Greek letter");
			if lone_kappa {
				self.sink.diag_full(
					Diagnostic::new(
						DiagnosticCode::AmbiguousSymbol,
						self.span(i, at + 1),
						"read as the Greek letter kappa",
					)
					.with_alternatives(&["an equals sign with nothing before it"]),
				);
			}
			return next;
		}
		if at >= self.cells.len() {
			let message = "dots 4-6 begins a sign that is not finished yet".to_string();
			return self.unknown(i, self.cells.len(), DiagnosticCode::PartialToken, message);
		}
		let message = "dots 4-6 is not followed here by anything it can introduce".to_string();
		self.unknown(i, i + 1, DiagnosticCode::UnexpectedToken, message)
	}

	/// Dot 6: capitalization indicator, or part of a complex-fraction
	/// indicator.
	fn dot_6(&mut self, i: usize) -> usize {
		let mut j = i;
		while self.cell(j) == Some(nem::DOT6) {
			j += 1;
		}
		// Rule 13.6, 13.8: one dot 6 per order of complexity.
		match self.ascii(j) {
			Some('?') => return self.open_fraction(i, j + 1, j - i, false),
			Some('/') => return self.fraction_line(i, j + 1, j - i),
			Some('#') => return self.close_fraction(i, j + 1, j - i, false),
			_ => {}
		}
		// Rule 5.
		if j == i + 1
			&& let Some(letter) = self.cell(j).and_then(nem::cell_letter)
		{
			return self.letter(i, j + 1, letter.to_ascii_uppercase(), "capital letter");
		}
		if j >= self.cells.len() {
			let message = "dot 6 begins a sign that is not finished yet".to_string();
			return self.unknown(i, j, DiagnosticCode::PartialToken, message);
		}
		let message = "the comma is not supported".to_string();
		self.unknown(i, i + 1, DiagnosticCode::UnsupportedConstruct, message)
	}
}

fn describe(cell: Cell) -> String {
	format!("{} (dots {})", cell.to_unicode(), cell.dots())
}
