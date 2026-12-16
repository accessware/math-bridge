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
//! * Dot 6 is the capitalization indicator before a letter (Rule 5), part
//!   of a complex-fraction indicator before one (Rule 13.6), a comma
//!   inside a numeral between two digits, and otherwise the comma between
//!   items (Rule 8.6).
//! * Letters that spell a function name are that name if what comes next
//!   could follow one: a space, a script, a comma, a closing sign, or the
//!   end (Rule 18). Before anything else they are letters. The reading is
//!   certain only once the space after the name has been seen.
//!
//! * Letters are also how words and abbreviations are written, which
//!   `words` deals with.
//!
//! # Spaces
//!
//! Four kinds of space are understood: those around a comparison sign
//! (Rule 21.13), the one after a comma (Rule 8.6.2), the one after a
//! function name (Rule 18.4.1), and those around words (Rule 10.6). Each
//! does something different to the level in effect (Rules 14.8.7, 14.8.2,
//! 14.8.4, and 14.8.3).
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

mod modifiers;
mod quotes;
mod words;

use quotes::{Quotes, closes_quotation};

use super::{
	Step,
	symbols::{
		self as nem, COMPARISON_SIGNS, GROUPING_SIGNS, OPERATION_SIGNS, PREFIX_SIGNS, PUNCTUATION, Sign, sign_for,
	},
};
use crate::{
	Notation, Options, Parsed,
	bars::{could_pair_otherwise, ends_operand, is_bar_group, may_open, such_that_is_due},
	braille::{BrailleEncoding, Cell},
	diag::{Diagnostic, DiagnosticCode},
	double_bars::join,
	faces::{self, Face},
	left::is_left_script,
	letters,
	map::Part,
	sink::Sink,
	symbols::{self as sym, FUNCTION_NAMES, OperatorClass, is_primes, operator_class},
	text::Span,
	tree::{Node, NodeId, NodeKind, Slot},
	words::ends_in_text,
};

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let encoding = options.nemeth.input.unwrap_or_else(|| BrailleEncoding::detect(input));
	let cells: Vec<(Option<Cell>, Span)> = input
		.char_indices()
		.map(|(start, ch)| {
			let cell = if ch.is_ascii_whitespace() { Some(Cell::BLANK) } else { encoding.decode(ch) };
			(cell, Span::new(start, start + ch.len_utf8()))
		})
		.collect();
	let mut ends = vec![None; cells.len() + 1];
	for (i, (cell, _)) in cells.iter().enumerate().rev() {
		ends[i] = cell.filter(|&cell| cell == nem::RADICAL || cell == nem::TERMINATION).or(ends[i + 1]);
	}
	let mut sink = Sink::new(input, Notation::Nemeth, &options.limits);
	let root = Frame::new(FrameKind::Root, sink.fresh(), 0, 0);
	let mut parser = Parser {
		text: input,
		cells,
		sink,
		stack: vec![root],
		context: Context::Start,
		owed: Vec::new(),
		finishing: false,
		stated: None,
		gap: None,
		letters_until: 0,
		mark_after_word: None,
		quotes: Quotes::default(),
		seen_abbreviation: false,
		ends,
		announced: Vec::new(),
		before_marker: Context::Start,
	};
	let mut i = 0;
	while i < parser.cells.len() {
		parser.settle_function_name();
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
	/// A left grouping sign, or a directly-over or directly-under indicator.
	Open,
	/// The multipurpose indicator of an expression that something is over or
	/// under (Rule 15.2.1).
	Modifies,
	/// The multipurpose indicator between a right vertical bar and a left
	/// one (Rule 24.1.i).
	BetweenBars,
	/// A minus sign at the start or after a space.
	LeadingMinus,
	/// A comma between items.
	Comma,
	/// The space after a comma.
	CommaSpace,
	/// A minus sign after the space after a comma.
	CommaMinus,
	/// The space after a function name.
	FunctionSpace,
	/// The space after an ellipsis, where what follows was found to be kappa
	/// and not an equals sign.
	KappaSpace,
	/// An ellipsis.
	Ellipsis,
	/// A mark of punctuation other than a comma.
	Punctuation,
	/// The space after one.
	PunctuationSpace,
	/// An opening quotation mark.
	OpenQuote,
	/// A short dash.
	Dash,
	/// The numeric indicator.
	Numeric,
	/// Something that was not understood. Whether a numeral after it takes
	/// the numeric indicator cannot be known, so either way is accepted.
	Unknown,
	Other,
}

impl Context {
	/// Rule 3.3.1: where a numeral takes the numeric indicator. After a
	/// comma and its space that is so unless the numeral begins an item of
	/// an enclosed list (Rule 3.5.2), which only the closing grouping sign
	/// can settle; see [`Parser::begins_group_item`].
	fn wants_numeric_indicator(self) -> bool {
		matches!(
			self,
			Context::Start
				| Context::Space
				| Context::ComparisonSpace
				| Context::LeadingMinus
				| Context::CommaSpace
				| Context::CommaMinus
				| Context::FunctionSpace
				| Context::Punctuation
				| Context::PunctuationSpace
				| Context::OpenQuote
				| Context::Dash
		)
	}

	/// Where the cells of a comparison sign are read as one.
	fn admits_comparison(self) -> bool {
		matches!(
			self,
			Context::Start
				| Context::Space
				| Context::ComparisonSpace
				| Context::Joined
				| Context::Open
				| Context::Modifies
				| Context::CommaSpace
				| Context::PunctuationSpace
				| Context::OpenQuote
				| Context::Dash
		)
	}

	/// True after the space that follows a comma, or a minus sign after it:
	/// where an item begins.
	fn begins_item(self) -> bool {
		matches!(self, Context::CommaSpace | Context::CommaMinus)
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
	/// Collecting what is over or under an expression.
	Modifier(Box<modifiers::Reading>),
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
	/// How many commas are among `items`.
	commas: usize,
	/// A sign of comparison, or a mark of punctuation other than a comma, has
	/// been read somewhere inside this frame, so it is not a list.
	rules_out_list: bool,
	/// For a group: the numerals that begin an item after a comma, each
	/// with whether it has a numeric indicator. For the numeral itself the
	/// span is the numeral's, otherwise the indicator's. Whether the
	/// indicator belongs there depends on whether the group turns out to be
	/// an enclosed list (Rule 3.5).
	item_numerals: Vec<(Span, bool)>,
	/// For a group opened by a vertical bar: the segment of the bar.
	bar_segment: usize,
	/// For such a group: the bar came after an operand, so it may not have
	/// been a left bar at all.
	after_operand: bool,
	/// The dots 5 among `items`.
	markers: Vec<modifiers::Marker>,
}

impl Frame {
	fn new(kind: FrameKind, id: NodeId, start: usize, content_start: usize) -> Frame {
		Frame {
			kind,
			id,
			start,
			content_start,
			items: Vec::new(),
			after_letter: false,
			after_numeric_subscript: false,
			commas: 0,
			rules_out_list: false,
			item_numerals: Vec::new(),
			bar_segment: 0,
			after_operand: false,
			markers: Vec::new(),
		}
	}

	fn is_bar_group(&self) -> bool {
		matches!(self.kind, FrameKind::Group { open } if open.print == sym::BAR)
	}

	/// True for a bar that will turn out to be a single one if what it is in
	/// ends before a partner comes. Until then it holds what follows it, but
	/// it does not keep anything around it from ending.
	fn may_be_single_bar(&self) -> bool {
		self.is_bar_group() && self.after_operand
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

/// A function name that has been read, while the space that belongs after
/// it and after anything it carries (Rule 18.4.1) has not come yet. Or a
/// shape, which has one if what follows identifies it (Rule 17.10.1).
#[derive(Clone, Copy)]
struct Owed {
	name: &'static str,
	node: NodeId,
	span: Span,
	/// The frame the name is in: how many frames the stack held when the
	/// name was read, and the id of the innermost.
	depth: usize,
	frame: NodeId,
	/// How many items that frame held, the name included.
	items: usize,
}

struct Parser<'a> {
	text: &'a str,
	cells: Vec<(Option<Cell>, Span)>,
	sink: Sink<'a>,
	/// Never empty: the first frame is the root.
	stack: Vec<Frame>,
	context: Context,
	/// The function names still waiting for their space, outermost first.
	/// There is more than one when a name is in a script of another.
	owed: Vec<Owed>,
	/// The input has ended, and what is still open stays open.
	finishing: bool,
	/// Where the last level indicator read ended.
	stated: Option<usize>,
	/// Where the last space that has a word beside it ended, and whether the
	/// word is the one before it.
	gap: Option<(usize, bool)>,
	/// The letters before this cell were found not to be a word.
	letters_until: usize,
	/// Where the last word ended, if a literary mark of punctuation follows.
	mark_after_word: Option<usize>,
	/// The opening quotation marks that have not been closed.
	quotes: Quotes,
	/// An abbreviation has been read.
	seen_abbreviation: bool,
	/// For each cell, which of a radical sign and a termination indicator is
	/// the first there or after it.
	ends: Vec<Option<Cell>>,
	/// The dots 5 that can only be multipurpose indicators of expressions
	/// with something over or under them, while that has not come.
	announced: Vec<Span>,
	/// What came before the last dot 5.
	before_marker: Context,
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

	/// True if digits begin at `i`, or a multipurpose indicator and digits
	/// that something is over or under (Rule 15.13.1).
	fn digits_at(&self, i: usize) -> bool {
		self.is_digit(i) || (self.cell(i) == Some(nem::DOT5) && self.is_digit(i + 1) && self.announces(i))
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
			|| (self.at(i, nem::BAR.braille) && self.stack.last().is_some_and(Frame::is_bar_group))
	}

	/// The mark of punctuation whose indicator is at `i` (Rule 8.2). An
	/// opening quotation mark is not among them, since nothing ends with
	/// one.
	fn punctuation_at(&self, i: usize) -> Option<&'static Sign> {
		if self.cell(i) != Some(nem::DOTS456) {
			return None;
		}
		self.sign_at(i + 1, PUNCTUATION).or_else(|| self.closing_quote_at(i))
	}

	/// True if nothing that could belong to the sign ending before `i`
	/// follows it: the input ends, or a space, a multipurpose indicator, or
	/// a right grouping sign comes next.
	fn sign_ends_at(&self, i: usize) -> bool {
		i >= self.cells.len()
			|| self.is_blank(i)
			|| self.cell(i) == Some(nem::DOT5)
			|| self.close_sign_at(i)
			|| self.punctuation_at(i).is_some()
			|| self.modifier_indicator_at(i)
	}

	/// The comparison sign spelled by the cells at `i`, if nothing but where
	/// it stands could make them something else.
	fn comparison_sign(&self, i: usize) -> Option<&'static Sign> {
		let uncontracted = &nem::UNCONTRACTED_RIGHT_ARROW;
		let negated = &nem::UNCONTRACTED_NOT_RIGHT_ARROW;
		let sign = match self.sign_at(i, COMPARISON_SIGNS) {
			None if self.at(i, uncontracted.braille) => uncontracted,
			None if self.at(i, negated.braille) => negated,
			sign => sign?,
		};
		let end = i + sign.braille.len();
		let is_one = match sign.print {
			// A tilde that means "not" has no space after it.
			sym::TILDE => {
				self.is_blank(end)
					|| (self.cell(end) == Some(nem::DOT5) && self.comparison_sign(end + 1).is_some())
					|| (self.context == Context::Modifies && self.modifier_indicator_at(end))
			}
			print if sym::is_arrow(print) => self.arrow_ends_at(end),
			// This is also "not" and the Greek letter kappa.
			sym::CONGRUENT => self.sign_ends_at(end),
			// These are also an indicator and a digit.
			sym::RATIO | sym::PROPORTION => self.sign_ends_at(end),
			// This is also the euro sign (Rule 23.13), which is unspaced
			// from what it applies to. The membership sign relates
			// something to what comes after a space.
			sym::ELEMENT => {
				(end >= self.cells.len() || self.is_blank(end))
					&& self.stack.last().is_some_and(|top| ends_operand(&top.items))
			}
			_ => true,
		};
		is_one.then_some(sign)
	}

	/// True if the arrow that this crate knows and that ends before `i` is
	/// all of what is there. A longer shaft, another arrowhead, or another
	/// arrow printed above or below it would follow directly.
	fn arrow_ends_at(&self, i: usize) -> bool {
		let has_head = self.ascii(i.wrapping_sub(1)) == Some('O');
		if has_head {
			return self.ascii(i) != Some('$');
		}
		self.sign_ends_at(i)
			|| self.level_step(i).is_some()
			|| matches!(self.ascii(i), Some('/' | '#' | ']'))
			|| (self.cell(i) == Some(nem::DOT6) && (i + 1 >= self.cells.len() || self.is_blank(i + 1)))
	}

	/// The comparison sign at `i`, if the cells there are one in `context`.
	fn comparison_at(&self, i: usize, context: Context) -> Option<&'static Sign> {
		if !context.admits_comparison() {
			return None;
		}
		// With nothing after it yet, a tilde after a space is a sign of
		// comparison if there is something for it to relate.
		let tilde = || {
			let sign = self.sign_at(i, COMPARISON_SIGNS).filter(|sign| sign.print == sym::TILDE)?;
			let end = i + sign.braille.len();
			let ends = end >= self.cells.len() || self.close_sign_at(end);
			let relates = self.stack.last().is_some_and(|top| ends_operand(&top.items));
			(context == Context::Space && ends && relates).then_some(sign)
		};
		let Some(sign) = self.comparison_sign(i).or_else(tilde) else { return self.such_that_at(i, context) };
		let end = i + sign.braille.len();
		let modified = matches!(self.cell(end), Some(nem::OVER | nem::UNDER));
		if self.cell(i) == Some(nem::DOT5) && !self.sign_ends_at(end) | modified && self.announces(i) {
			// This dot 5 is the multipurpose indicator, unless the one before
			// it is, and this is the sign that is modified.
			let sign_modified = context == Context::Modifies && modified && self.sign_is_modified(end);
			if !sign_modified {
				return None;
			}
		}
		if context == Context::Modifies && modified && matches!(sign.print, sym::EQUALS | sym::GREATER) {
			return self.sign_is_modified(end).then_some(sign);
		}
		if matches!(sign.print, sym::RATIO | sym::PROPORTION)
			&& matches!(context, Context::Start | Context::Open | Context::CommaSpace | Context::PunctuationSpace)
		{
			return None;
		}
		if sign.print == sym::EQUALS {
			// Dots 4-6, 1-3 is also the Greek letter kappa.
			let quoted = || self.stack.last().and_then(|top| top.items.last()).is_some_and(closes_quotation);
			let kappa = match context {
				// A quotation that has closed is an operand, and the sign is
				// an equals sign before anything is typed after it.
				Context::PunctuationSpace if quoted() => false,
				// An operand is due after a comparison sign and its space;
				// two comparison signs in a row are joined by a dot 5
				// instead (Rule 24.1.f).
				Context::ComparisonSpace => true,
				// With nothing before it, it is an equals sign only if it is
				// spaced like one and an operand follows. An item after a comma
				// is in the same position.
				Context::Start
				| Context::Open
				| Context::Modifies
				| Context::CommaSpace
				| Context::Dash
				| Context::PunctuationSpace => !self.stands_as_comparison(end),
				// `"="` (Example 8-19).
				Context::OpenQuote => !self.stands_as_comparison(end) && self.punctuation_at(end).is_none(),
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
			// (Rule 3.3), nor does one that begins an item of an enclosed
			// list (Rule 3.5.2), so there the same cells are also the numeral
			// `.1`. As with kappa, they are a comparison sign only if they
			// are spaced like one and an operand follows.
			let bare_numeral = matches!(context, Context::Open | Context::Modifies)
				|| (context.begins_item() && self.begins_group_item());
			if sign.print == sym::GREATER && bare_numeral && !self.stands_as_comparison(end) {
				return None;
			}
		}
		Some(sign)
	}

	/// The vertical bar at `i`, if it is the one that means "such that"
	/// (Rule 21.7). Only the spaces show that (Rule 21.13): the other bars
	/// have no space after them if they are left ones, and none before them
	/// if they are right ones or stand for an operation.
	fn such_that_at(&self, i: usize, context: Context) -> Option<&'static Sign> {
		let top = self.stack.last()?;
		if !self.at(i, nem::BAR.braille) {
			return None;
		}
		if top.is_bar_group() {
			// A right bar has no space before it, unless a function name or
			// an ellipsis needs one there. With a space on each side this is
			// "such that", and the bar before it was a single one.
			let spaced = context == Context::Space && (self.is_blank(i + 1) || i + 1 >= self.cells.len());
			return (spaced && top.may_be_single_bar() && such_that_is_due(&top.items)).then_some(&nem::SUCH_THAT);
		}
		let begins = matches!(context, Context::Start | Context::Open);
		if self.is_blank(i + 1) || (!begins && self.spaced_after_bar(i)) {
			return Some(&nem::SUCH_THAT);
		}
		let function = self.owed.last().is_some_and(|owed| self.function_space_fits(owed));
		(i + 1 >= self.cells.len() && context == Context::Space && !function && such_that_is_due(&top.items))
			.then_some(&nem::SUCH_THAT)
	}

	/// True if what comes after the bar at `i` is what comes after a sign of
	/// comparison: a space, or something that takes none before it.
	fn spaced_after_bar(&self, i: usize) -> bool {
		self.is_blank(i + 1)
			|| self.sign_at(i + 1, GROUPING_SIGNS).is_some_and(|s| operator_class(s.print) == OperatorClass::Close)
			|| (self.cell(i + 1) == Some(nem::DOT6) && (i + 2 >= self.cells.len() || self.is_blank(i + 2)))
			|| (self.cell(i + 1) == Some(nem::DOT5) && self.comparison_sign(i + 2).is_some())
	}

	/// True if a comparison sign that ends before `end` and has nothing
	/// before it is nevertheless written like one: a space and then an
	/// operand follow it, or a dot 5 joins it to another comparison sign.
	fn stands_as_comparison(&self, end: usize) -> bool {
		let mut after = end;
		while self.is_blank(after) {
			after += 1;
		}
		// An ellipsis has a space before it whatever comes before that (Rule
		// 8.8.1), so it shows nothing.
		let operand_follows = after > end
			&& after < self.cells.len()
			&& self.restated_comparison(after).is_none()
			&& !self.ellipsis_at(self.after_level_indicators(after));
		operand_follows || self.joins_comparison(end)
	}

	/// True if a dot 5 at `i` joins the comparison sign before it to another
	/// (Rule 24.1.f). The last sign so joined has its space and an operand
	/// after it, or it would be a letter or a numeral on the baseline, and
	/// the dot 5 the baseline indicator.
	fn joins_comparison(&self, mut i: usize) -> bool {
		let mut joined = false;
		while self.cell(i) == Some(nem::DOT5)
			&& let Some(sign) = self.comparison_sign(i + 1)
		{
			joined = true;
			i += 1 + sign.braille.len();
		}
		let mut after = i;
		while self.is_blank(after) {
			after += 1;
		}
		joined && after > i && after < self.cells.len() && !self.ellipsis_at(self.after_level_indicators(after))
	}

	/// The comparison sign at `i`, or after the level indicators there: the
	/// level of a comparison sign in a script is restated between the space
	/// and the sign (Rule 14.8.7). Some of the signs begin with dot 5
	/// themselves.
	fn restated_comparison(&self, mut i: usize) -> Option<(usize, &'static Sign)> {
		loop {
			if let Some(sign) = self.comparison_sign(i) {
				return Some((i, sign));
			}
			if self.at(i, nem::BAR.braille) && self.spaced_after_bar(i) {
				return Some((i, &nem::SUCH_THAT));
			}
			if self.level_step(i).is_none() && self.cell(i) != Some(nem::DOT5) {
				return None;
			}
			i += 1;
		}
	}

	/// Whether dots 4-6, 1-3 ending before `end`, where either could come,
	/// is an equals sign rather than kappa, and whether that is certain. An
	/// equals sign has a space and an operand after it. If the same cells
	/// come after the space, one of the two is the sign, and what comes
	/// after them decides.
	fn equals_or_kappa(&self, mut end: usize) -> (bool, bool) {
		let mut equals = true;
		loop {
			if self.joins_comparison(end) {
				return (equals, true);
			}
			let mut after = end;
			while self.is_blank(after) {
				after += 1;
			}
			if after == end || after >= self.cells.len() {
				// With something joined to it, it is a letter.
				return (!equals, !self.sign_ends_at(end));
			}
			match self.restated_comparison(after) {
				// The space before an ellipsis is its own: see
				// `stands_as_comparison`.
				None => return (equals, !self.ellipsis_at(self.after_level_indicators(after))),
				Some((at, next)) if next.print == sym::EQUALS => {
					equals = !equals;
					end = at + next.braille.len();
				}
				Some(_) => return (!equals, true),
			}
		}
	}

	/// Reads whatever begins at cell `i` and returns the index after it.
	fn step(&mut self, i: usize, after_letter: bool, after_numeric_subscript: bool) -> usize {
		let Some(cell) = self.cell(i) else { return self.invalid(i) };
		if cell == Cell::BLANK {
			return self.space(i);
		}
		if let Some(next) = self.modifier_sign(i) {
			return next;
		}
		if let Some(next) = self.contracted_bar(i, after_letter) {
			return next;
		}
		if let Some(sign) = self.comparison_at(i, self.context) {
			return self.comparison(i, sign);
		}
		if let Some(next) = self.quotation_mark(i) {
			return next;
		}
		if let Some(sign) = self.punctuation_at(i) {
			return self.punctuation(i, i + 1, sign);
		}
		// Rule 8.3.4: only the first mark of several has the indicator. A
		// numeral after one has the numeric indicator (Rule 3.3.2).
		if self.context == Context::Punctuation
			&& let Some(sign) = self.sign_at(i, PUNCTUATION)
		{
			return self.punctuation(i, i, sign);
		}
		if self.mark_after_word == Some(i) {
			// Rule 8.3.2.
			if cell == nem::LITERARY_COMMA {
				return self.literary_comma(i);
			}
			if let Some(sign) = self.sign_at(i, PUNCTUATION) {
				return self.punctuation(i, i, sign);
			}
		}
		if let Some(next) = self.dash(i) {
			return next;
		}
		if let Some(next) = self.diagonal_fraction_line(i) {
			return next;
		}
		if i >= self.letters_until && self.context != Context::Numeric {
			if let Some(word) = self.word_at(i) {
				return self.word(i, word);
			}
			self.letters_until = self.letters_end(i);
		}
		if let Some(next) = self.styled_letter(i) {
			return next;
		}
		// `+----` is a plus sign and a long dash that lacks its space.
		let long_dash = cell == Cell::ascii(b'+') && self.ellipsis_at(i + 1);
		if let Some(sign) = self.sign_at(i, OPERATION_SIGNS) {
			let plus = sign_for(OPERATION_SIGNS, sym::PLUS).filter(|_| long_dash);
			return self.operation(i, plus.unwrap_or(sign));
		}
		if let Some(sign) = self.sign_at(i, PREFIX_SIGNS) {
			return self.prefix_sign(i, sign);
		}
		if let Some(sign) = self.sign_at(i, GROUPING_SIGNS) {
			return if operator_class(sign.print) == OperatorClass::Open {
				self.open_group(i, sign)
			} else {
				self.close_group(i, sign)
			};
		}
		if self.at(i, nem::BAR.braille) {
			return self.bar(i);
		}
		match cell.to_ascii() {
			'#' => self.numeric_indicator_or_fraction_close(i),
			'0'..='9' => self.number(i, after_letter),
			'.' => self.dots_46(i, after_letter),
			',' => self.dot_6(i),
			'"' => self.dot_5(i),
			'[' => self.contracted_comma(i),
			'&' => self.factorial(i),
			'\'' => self.dots_3(i),
			'^' | ';' => self.level_or_letter_indicator(i, after_numeric_subscript),
			'?' => self.open_fraction(i, i + 1, 0, false),
			'/' => self.fraction_line(i, i + 1, 0),
			'>' => self.radical_sign(i, i + 1, 0),
			'<' | '%' => {
				if let Some(next) = self.sign_with_bar(i) {
					next
				} else if cell == nem::UNDER
					|| self.modifier_indicator_at(i)
					|| (!self.waits_for_modifier() && self.termination_first(i + 1))
				{
					self.modifier(i)
				} else {
					self.open_index(i, i + 1, 0)
				}
			}
			'!' => match self.sign_at(i, nem::INTEGRALS) {
				Some(sign) => self.integral(i, sign),
				None => self.prefix_cell(i, "dots 2-3-4-6"),
			},
			']' => self.terminate_radical(i, i + 1, 0),
			'=' => self.omission(i),
			'_' => match self.ascii(i + 1) {
				// Rule 13.4: the mixed-number fraction indicators.
				Some('?') => self.open_fraction(i, i + 2, 0, true),
				Some('#') => self.close_fraction(i, i + 2, 0, true),
				Some('0') => self.empty_set(i),
				_ => self.prefix_cell(i, "dots 4-5-6"),
			},
			'@' if self.at(i, nem::PARTIAL.braille) => self.sign_identifier(i, &nem::PARTIAL),
			'@' if let Some(sign) = self.sign_at(i, &nem::CURRENCY) => self.sign_identifier(i, sign),
			'@' if self.at(i, nem::PERCENT.braille) => self.operation(i, &nem::PERCENT),
			'@' => self.prefix_cell(i, "dot 4"),
			'$' => match self.shape_at(i) {
				Some(sign) => self.shape(i, sign),
				None => self.other_shape(i),
			},
			c @ 'A'..='Z' => match self.function_name_at(i) {
				Some(name) => self.function_name(i, name),
				None => self.letter(i, i + 1, c.to_ascii_lowercase(), "letter"),
			},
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

	/// Rule 7.2.1: a letter in a typeface is its typeform indicator, its
	/// alphabetic indicator, and the letter. Rule 6.2: a German letter is the
	/// German-letter indicator and the letter. Reads one at `i`, if there is
	/// one, or what has been typed of one at the end of the input.
	fn styled_letter(&mut self, i: usize) -> Option<usize> {
		for &(face, typeform) in &nem::TYPEFORMS {
			if !self.at(i, typeform) {
				continue;
			}
			let mut j = i + typeform.len();
			let greek = match face {
				Face::Fraktur => false,
				_ if self.cell(j) == Some(nem::SUBSCRIPT) => false,
				Face::Bold if self.cell(j) == Some(nem::DOTS46) => true,
				// The same cells begin other signs.
				_ => continue,
			};
			j += usize::from(face != Face::Fraktur);
			let capital = self.cell(j) == Some(nem::DOT6);
			j += usize::from(capital);
			let letter = self.cell(j).and_then(|cell| match greek {
				true => letters::cell_greek(cell, capital),
				false => letters::cell_letter(cell).map(|c| if capital { c.to_ascii_uppercase() } else { c }),
			});
			let Some(styled) = letter.and_then(|letter| faces::styled(face, letter)) else {
				if face == Face::Fraktur {
					// Dots 4-5-6 begins much else.
					continue;
				}
				if j >= self.cells.len() {
					let message = format!("a {} letter, with the letter not typed yet", face.name());
					return Some(self.unknown(i, j, DiagnosticCode::PartialToken, message));
				}
				return None;
			};
			let label = match face {
				Face::Bold => "boldface letter",
				Face::DoubleStruck => "barred letter",
				Face::Script => "script letter",
				Face::SansSerif => "sans-serif letter",
				Face::Fraktur => "German letter",
			};
			return Some(self.letter(i, j + 1, styled, label));
		}
		None
	}

	/// Rule 23.7. The same cells are the punctuation indicator and a closing
	/// quotation mark (Rule 8 list), which comes after something. They are
	/// read as that if an opening one came before: see
	/// [`Parser::closing_quote_at`].
	fn empty_set(&mut self, i: usize) -> usize {
		let j = i + nem::EMPTY_SET.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Identifier(sym::EMPTY_SET.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, nem::EMPTY_SET.name);
		let spaced = i > 0 && self.is_blank(i - 1);
		if !spaced && ends_operand(&self.top().items) {
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as the empty set")
					.with_node(node.id)
					.with_alternatives(&["a closing quotation mark whose opening one is not here"]),
			);
		}
		self.push_item(node);
		self.context = Context::Other;
		j
	}

	/// A sign that stands for a thing, as `∞` does.
	fn sign_identifier(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Identifier(sign.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, sign.name);
		self.push_item(node);
		self.context = Context::Other;
		j
	}

	// ----- shapes (Rule 17) -----

	/// The shape at `i`, if it is one this crate knows and nothing after it
	/// says that it is part of a longer sign.
	fn shape_at(&self, i: usize) -> Option<&'static Sign> {
		let sign = self.sign_at(i, nem::SHAPES)?;
		let j = i + sign.braille.len();
		// An arrow with one barb, or whose shaft is still to come.
		// But a bar that closes, or a factorial sign that something ends
		// after, is no part of one.
		let ends = self.sign_ends_at(j + 1) || self.cell(j + 1) == Some(nem::TERMINATION);
		let other = self.close_sign_at(j) || (self.ascii(j) == Some('&') && ends);
		let arrow = sign.print == sym::ANGLE
			&& !other
			&& matches!(self.ascii(j), Some('3' | '1' | '7' | '9' | '5' | '*' | '$' | '\\' | '&' | 'O'));
		// A regular polygon is written with its number of sides (Rule 17.1).
		let polygon = self.cell(j - 1).and_then(nem::cell_digit).is_some() && self.is_digit(j);
		// Rule 17.5: a shape with something inside it.
		let interior = self.at(j, "_$");
		(!arrow && !polygon && !interior && !self.plural_at(i, j) && !self.modified_shape_at(j)).then_some(sign)
	}

	/// True if the `s` at `j`, after the shape at `i`, is its plural ending
	/// (Rule 17.9). Between two things the shape stands for something
	/// omitted, and it is a letter.
	fn plural_at(&self, i: usize, j: usize) -> bool {
		let spaced = i > 0 && self.is_blank(i - 1);
		let between = !spaced && self.stack.last().is_some_and(|top| ends_operand(&top.items));
		self.ascii(j) == Some('S') && !between
	}

	/// True if dots 4-6 at `j` changes the structure of the shape before it
	/// (Rule 17.4), as in `$[.r]`. In a radical the termination indicator is
	/// the radical's.
	fn modified_shape_at(&self, j: usize) -> bool {
		// None of the changes has more than two letters.
		let letters = (j + 1..j + 4).take_while(|&k| self.cell(k).and_then(letters::cell_letter).is_some()).count();
		self.cell(j) == Some(nem::DOTS46)
			&& matches!(letters, 1 | 2)
			&& self.cell(j + 1 + letters) == Some(nem::TERMINATION)
			&& !self.stack.iter().any(|f| matches!(f.kind, FrameKind::Radical { .. } | FrameKind::Modifier(_)))
	}

	fn shape(&mut self, i: usize, sign: &'static Sign) -> usize {
		let after_operand = ends_operand(&self.top().items);
		let j = self.sign_identifier(i, sign);
		let span = self.span(i, j);
		let (depth, frame) = (self.stack.len(), self.top());
		let (node, frame, items) = (frame.items.last().map_or(frame.id, |shape| shape.id), frame.id, frame.items.len());
		self.owed.push(Owed { name: sign.print, node, span, depth, frame, items });
		if self.cell(j).and_then(letters::cell_letter).is_some() || self.is_digit(j) || self.capital_at(j) {
			let diagnostic = if !after_operand {
				Diagnostic::new(
					DiagnosticCode::MissingSpace,
					span,
					"a shape and the letter or the numeral that identifies it have a space between them (Nemeth Rule \
					 17.10.1)",
				)
			} else if self.ascii(j) == Some('S') {
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a shape and then the letter s")
					.with_alternatives(&["the plural of the shape"])
			} else {
				return j;
			};
			self.sink.diag_full(diagnostic.with_node(node));
		}
		j
	}

	/// True if a capital letter begins at `i`.
	fn capital_at(&self, i: usize) -> bool {
		self.cell(i) == Some(nem::DOT6) && self.cell(i + 1).and_then(letters::cell_letter).is_some()
	}

	// ----- function names (Rule 18) -----

	/// The longest function name spelled by the letters at `i`, if what
	/// follows it is something that can follow a function name.
	///
	/// A function name is written as its letters (Rule 18.1), which are the
	/// same cells as those letters side by side. Rule 18.4.1 puts a space
	/// after the name, or after what it carries, so the letters are a name
	/// only before a space, a script, or something that takes no space
	/// before it. Before a letter, a numeral, an opening sign, or a sign of
	/// operation they can only be letters.
	fn function_name_at(&self, i: usize) -> Option<&'static str> {
		let spelled = |name: &str| {
			name.bytes().enumerate().all(|(k, b)| self.ascii(i + k) == Some(b.to_ascii_uppercase() as char))
		};
		FUNCTION_NAMES
			.iter()
			.copied()
			.filter(|name| spelled(name) && self.ends_function_name(i + name.len()))
			.max_by_key(|name| name.len())
	}

	/// True if the cell at `j` could come straight after a function name.
	fn ends_function_name(&self, j: usize) -> bool {
		if j >= self.cells.len() || self.is_blank(j) || self.close_sign_at(j) {
			return true;
		}
		if self.punctuation_at(j).is_some() {
			return true;
		}
		match self.ascii(j) {
			// A superscript or subscript of the name, or a prime.
			Some('^' | ';' | '\'') => true,
			// The baseline indicator, where the script the name is in ends.
			// On the baseline dot 5 is the multipurpose indicator, which
			// comes between a letter and a numeral (Rule 24.1.b).
			Some('"') => !self.level().is_empty(),
			// A numeric subscript without an indicator (Rule 14.6).
			Some('0'..='9') => self.level().is_empty(),
			// Signs that close what the name is inside. Example 18-21 has
			// a closing fraction indicator straight after `cos`.
			Some('/' | '#' | ']' | '[') => true,
			Some('>') => self.stack.iter().any(|f| matches!(f.kind, FrameKind::RadicalIndex { .. })),
			Some('<' | '%') => self.modifier_indicator_at(j),
			Some(',') => {
				let mut k = j;
				while self.cell(k) == Some(nem::DOT6) {
					k += 1;
				}
				match self.ascii(k) {
					// The line or the end of a complex fraction.
					Some('/' | '#') => true,
					// The beginning of one.
					Some('?') => false,
					// A capital letter. Anything else is a comma.
					_ => !(k == j + 1 && self.cell(k).and_then(letters::cell_letter).is_some()),
				}
			}
			// A numeric subscript that begins with a decimal point.
			Some('.') if self.level().is_empty() && self.is_digit(j + 1) => true,
			Some('.') => {
				// The termination indicator of a nested radical.
				let mut k = j;
				while self.cell(k) == Some(nem::DOTS46) {
					k += 1;
				}
				self.ascii(k) == Some(']')
			}
			_ => false,
		}
	}

	fn function_name(&mut self, i: usize, name: &'static str) -> usize {
		let j = i + name.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Identifier(name.to_string()), span);
		let id = node.id;
		self.sink.seg(span, id, Part::Atom, "function name");
		self.push_item(node);
		// Rule 14.6: digits straight after the name are its subscript.
		self.top().after_letter = true;
		self.context = Context::Other;
		let depth = self.stack.len();
		let frame = self.top();
		let owed = Owed { name, node: id, span, depth, frame: frame.id, items: frame.items.len() };
		self.owed.push(owed);
		j
	}

	/// True while nothing has followed the function name but superscripts
	/// and subscripts of its own.
	fn function_name_is_open(&self, owed: &Owed) -> bool {
		let Some(frame) = self.stack.get(owed.depth - 1).filter(|frame| frame.id == owed.frame) else { return false };
		match self.stack.get(owed.depth) {
			None => frame.items.len() == owed.items,
			// The name, with its scripts so far, is the base of this one.
			Some(above) => {
				(above.is_script() || matches!(above.kind, FrameKind::Modifier(_)))
					&& frame.items.len() + 1 == owed.items
			}
		}
	}

	/// True if a space here is the one after the function name: the name is
	/// open, and nothing but its own scripts is open after it.
	fn function_space_fits(&self, owed: &Owed) -> bool {
		self.function_name_is_open(owed)
			&& self.stack[owed.depth..].iter().all(|f| f.is_script() || f.may_be_single_bar())
	}

	/// True if the space is between the words of a phrase in the script of a
	/// shape, where the level is stated again after it (Example 14-76).
	fn phrase_goes_on(&self, owed: &Owed, target: &[Step], k: usize) -> bool {
		sym::is_shape(owed.name)
			&& self.stack.len() > owed.depth
			&& !target.is_empty()
			&& target == self.level()
			&& self.stack.last().and_then(|top| top.items.last()).is_some_and(ends_in_text)
			&& self.letters_end(k) > k
	}

	/// Called before each cell is read. If something other than a space
	/// has come after a function name, the name was read without the one
	/// thing that tells it from letters.
	fn settle_function_name(&mut self) {
		while let Some(&owed) = self.owed.last()
			&& !self.function_name_is_open(&owed)
		{
			self.owed.pop();
			self.function_name_without_space(owed);
		}
	}

	fn function_name_without_space(&mut self, owed: Owed) {
		// What can follow a shape with no space does not change it.
		if sym::is_shape(owed.name) {
			return;
		}
		self.sink.diag_full(
			Diagnostic::new(
				DiagnosticCode::AmbiguousSymbol,
				owed.span,
				format!("read as the function name {:?}", owed.name),
			)
			.with_node(owed.node)
			.with_alternatives(&["letters written side by side, which are the same braille"]),
		);
	}

	// ----- commas (Rules 8.6, 3.5, and 14.7) -----

	/// True if a numeral read now begins an item directly inside grouping
	/// signs. Whether it takes the numeric indicator is decided when the
	/// group closes.
	fn begins_group_item(&self) -> bool {
		self.context.begins_item() && self.stack.last().is_some_and(|f| matches!(f.kind, FrameKind::Group { .. }))
	}

	fn comma(&mut self, i: usize) -> usize {
		let span = self.span(i, i + 1);
		// Rule 14.8.2: a comma ends the effect of any level indicator.
		let ended = self.stack.iter().rposition(|f| !f.is_script() && !f.may_be_single_bar()).map_or(0, |i| i + 1);
		if let Some(script) = self.stack[ended..].iter().position(Frame::is_script) {
			while self.stack.len() > ended + script {
				self.pop_open(span.start);
			}
		}
		if !self.level().is_empty() {
			self.sink.diag(
				DiagnosticCode::UnexpectedToken,
				span,
				"a comma between items in a superscript or subscript is written as the contracted comma, with no \
				 space after it (Nemeth Rule 14.7)",
			);
		}
		let node = self.sink.node(NodeKind::Operator(sym::COMMA.to_string()), span);
		let id = node.id;
		self.sink.seg(span, id, Part::Atom, "comma");
		self.push_item(node);
		self.top().commas += 1;
		if i + 1 >= self.cells.len() {
			// The other uses of dot 6 all have something after it.
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a comma")
					.with_node(id)
					.with_alternatives(&[
						"the capitalization indicator of a letter still to come",
						"the beginning of a complex-fraction indicator",
					]),
			);
		} else if !self.is_blank(i + 1) && !self.closes_at(i + 1) {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::MissingSpace,
					Span::empty(span.end),
					"a space is left after a comma between items (Nemeth Rule 8.6.2)",
				)
				.with_node(id),
			);
		}
		self.context = Context::Comma;
		i + 1
	}

	/// Reads a mark of punctuation at `at`, after its indicator if that is at
	/// `i`.
	fn punctuation(&mut self, i: usize, at: usize, sign: &'static Sign) -> usize {
		let j = at + sign.braille.len();
		// Rule 14.8.2: the punctuation indicator ends the effect of any level
		// indicator, except one straight before it (Example 14-67).
		if self.stated != Some(i) && at > i {
			let start = self.offset(i);
			let ended = self.stack.iter().rposition(|f| !f.is_script() && !f.may_be_single_bar()).map_or(0, |i| i + 1);
			if let Some(script) = self.stack[ended..].iter().position(Frame::is_script) {
				while self.stack.len() > ended + script {
					self.pop_open(start);
				}
			}
			if !self.level().is_empty() {
				let message = "in something that is itself in a superscript or subscript, the level is stated again before \
				               the punctuation indicator, which would otherwise return to the baseline (Nemeth Rule \
				               14.8.2)";
				self.sink.diag(DiagnosticCode::MissingIndicator, self.span(i, at), message);
			}
		}
		let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), self.span(i, j));
		if at > i {
			self.sink.seg(self.span(i, at), node.id, Part::Extra, "punctuation indicator");
		}
		self.sink.seg(self.span(at, j), node.id, Part::Atom, sign.name);
		self.push_item(node);
		for frame in &mut self.stack {
			frame.rules_out_list = true;
		}
		self.context = Context::Punctuation;
		j
	}

	/// True if a closing grouping sign or a termination indicator is at `i`:
	/// something that ends what a comma is in, so that no space is due
	/// between them.
	fn closes_at(&self, i: usize) -> bool {
		let mut j = i;
		while self.cell(j) == Some(nem::DOTS46) {
			j += 1;
		}
		(j == i && self.close_sign_at(i)) || self.cell(j) == Some(nem::TERMINATION) || self.punctuation_at(i).is_some()
	}

	/// Rule 14.7: in a superscript or subscript, one cell stands for the
	/// comma between two items and for the space after it. It leaves the
	/// level as it is (Rule 14.8.2).
	fn contracted_comma(&mut self, i: usize) -> usize {
		let span = self.span(i, i + 1);
		let node = self.sink.node(NodeKind::Operator(sym::COMMA.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, "contracted comma");
		if self.level().is_empty() {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::UnexpectedToken,
					span,
					"the contracted comma is used only in a superscript or subscript (Nemeth Rule 14.7); on the \
					 baseline a comma is dot 6 and a space",
				)
				.with_node(node.id),
			);
		}
		self.push_item(node);
		self.top().commas += 1;
		self.context = Context::Other;
		i + 1
	}

	/// Rule 3.5: when grouping signs close, it is known whether they enclose
	/// a list, and so whether the numerals that begin its items were right
	/// to have, or not to have, a numeric indicator.
	fn check_item_numerals(&mut self, frame: &Frame) {
		// Rule 3.5.1: items separated by commas, with no sign of
		// comparison anywhere among them.
		let list = frame.commas > 0 && !frame.rules_out_list;
		for &(span, indicator) in &frame.item_numerals {
			if list && indicator {
				self.sink.diag(
					DiagnosticCode::MisplacedIndicator,
					span,
					"a numeral that begins an item of an enclosed list takes no numeric indicator (Nemeth Rule 3.5.2)",
				);
			} else if !list && !indicator {
				self.sink.diag(
					DiagnosticCode::MissingIndicator,
					span,
					"a numeral after a space takes the numeric indicator (Nemeth Rule 3.3.1); these grouping signs \
					 do not enclose a list, because a sign of comparison or other punctuation is inside them (Nemeth \
					 Rule 3.5.1)",
				);
			}
		}
	}

	fn number(&mut self, i: usize, after_letter: bool) -> usize {
		let mut text = String::new();
		let mut j = i;
		loop {
			if let Some(digit) = self.cell(j).and_then(nem::cell_digit) {
				text.push(digit);
				j += 1;
			} else if self.cell(j) == Some(nem::DOT6)
				&& text.ends_with(|c: char| c.is_ascii_digit())
				&& !text.contains('.')
				&& self.digits_at(j + 1)
			{
				// Rule 8.6.2: a comma inside a numeral has no space after
				// it, which is what tells it from a comma between items.
				text.push(',');
				j += 1;
			} else if self.cell(j) == Some(nem::DOTS46) && !text.contains('.') {
				// A decimal point belongs to the numeral if a digit follows
				// (Rule 3.2). At the end of a numeral it is followed by a
				// space, by nothing, by the multipurpose indicator, or by a
				// comma, which needs no indicator before it (Rule 24.1.g);
				// before any other cell, dots 4-6 begins the next sign.
				let comma = self.cell(j + 1) == Some(nem::CONTRACTED_COMMA)
					|| (self.cell(j + 1) == Some(nem::DOT6) && (j + 2 >= self.cells.len() || self.is_blank(j + 2)));
				let trailing = !text.is_empty()
					&& (j + 1 >= self.cells.len()
						|| self.is_blank(j + 1)
						|| self.cell(j + 1) == Some(nem::DOT5)
						|| self.punctuation_at(j + 1).is_some()
						|| comma);
				if !self.digits_at(j + 1) && !trailing {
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
			let label = match self.cell(k) {
				Some(nem::DOTS46) => "decimal point",
				Some(nem::DOT6) => "comma",
				_ => "digit",
			};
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
			let sub = Some(Box::new(self.sink.node(NodeKind::Row(vec![number]), span)));
			// After primes the subscript joins them on the same base (Rule
			// 14.12.2, Example 14-39).
			let scripts = match base {
				Node { id, kind: NodeKind::Scripts { base, sub: None, sup: Some(sup), open } } if is_primes(&sup) => {
					self.sink.node_with(id, NodeKind::Scripts { base, sub, sup: Some(sup), open }, whole)
				}
				base => self.sink.node(NodeKind::Scripts { base: Box::new(base), sub, sup: None, open: None }, whole),
			};
			self.push_item(scripts);
			self.top().after_numeric_subscript = true;
			self.context = Context::Other;
			return j;
		}

		if self.begins_group_item() {
			self.top().item_numerals.push((span, false));
		} else if self.context.wants_numeric_indicator() && j == self.cells.len() && self.at(i, "8") && j == i + 1 {
			// Nothing is wrong yet: with more to come it could be a
			// quotation.
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					span,
					"read as a numeral, though it has no numeric indicator (Nemeth Rule 3.3.1)",
				)
				.with_alternatives(&["an opening quotation mark"]),
			);
		} else if self.context.wants_numeric_indicator() {
			self.sink.diag(
				DiagnosticCode::MissingIndicator,
				span,
				"a numeral at the start or after a space takes the numeric indicator (Nemeth Rule 3.3.1)",
			);
		}
		// Dots 4-6, 2 right after a left grouping sign, with nothing joined
		// to it, is the numeral `.1` and also the sign "greater than".
		let lone_point_one = (self.context == Context::Open || self.begins_group_item())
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
		let minus = sign.print == sym::MINUS;
		self.context = match self.context {
			Context::Start
			| Context::Space
			| Context::ComparisonSpace
			| Context::FunctionSpace
			| Context::Punctuation
			| Context::PunctuationSpace
			| Context::OpenQuote
			| Context::Dash
				if minus =>
			{
				Context::LeadingMinus
			}
			Context::CommaSpace if minus => Context::CommaMinus,
			_ => Context::Other,
		};
		j
	}

	/// A quantifier (Rule 23.17), or a tilde that means "not" (Rule 20.9).
	fn prefix_sign(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		if sign.print == sym::TILDE
			&& let Some(end) = self.compound_tilde_end(j)
		{
			let message = "signs of comparison made of a tilde and another sign are not supported".to_string();
			return self.unknown(i, end, DiagnosticCode::UnsupportedConstruct, message);
		}
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), span);
		let id = node.id;
		// The spaces are what tell a tilde that relates two things.
		let relates = sign.print == sym::TILDE && self.context == Context::Other && ends_operand(&self.top().items);
		self.sink.seg(span, id, Part::Atom, if relates { "tilde" } else { sign.name });
		if relates {
			let message = "a space is left on each side of a tilde that relates two things (Nemeth Rule 21.13)";
			let diagnostic = Diagnostic::new(DiagnosticCode::MissingSpace, span, message);
			self.sink.diag_full(diagnostic.with_node(id));
		}
		self.push_item(node);
		self.context = Context::Other;
		// Rule 23.17: straight after the existential quantifier, a vertical
		// bar means "exactly one".
		let one = &nem::EXACTLY_ONE;
		if sign.print == sym::EXISTS && self.at(j, one.braille) {
			let span = self.span(j, j + 1);
			let node = self.sink.node(NodeKind::Operator(one.print.to_string()), span);
			self.sink.seg(span, node.id, Part::Atom, one.name);
			self.push_item(node);
			return j + 1;
		}
		j
	}

	/// Where a sign of comparison made of a tilde and what is printed above
	/// or below it ends (Rule 21.9), if the tilde that ends before `i` is the
	/// beginning of one.
	fn compound_tilde_end(&self, i: usize) -> Option<usize> {
		let tilde = sign_braille(sym::TILDE);
		let mut end = i;
		loop {
			if self.ascii(end) == Some(':') {
				end += 1;
			} else if self.at(end, tilde) {
				end += tilde.len();
			} else {
				break;
			}
		}
		// Dots 4-6, 1-3 may also be kappa, with "not" before it.
		let equals = sign_braille(sym::EQUALS);
		if self.at(end, equals) && self.context.admits_comparison() {
			let after = end + equals.len();
			let joined = self.cell(after) == Some(nem::DOT5) && self.comparison_sign(after + 1).is_some();
			if after >= self.cells.len() || self.is_blank(after) || self.close_sign_at(after) || joined {
				end = after;
			}
		}
		(end > i).then_some(end)
	}

	/// What begins with the shape indicator and is not an arrow or a shape
	/// this crate knows: another arrow (Rule 22), or another shape
	/// (Rule 17).
	fn other_shape(&mut self, i: usize) -> usize {
		let mut j = i + 1;
		loop {
			j += match self.ascii(j) {
				Some(
					'<' | '%' | '^' | ';' | '_' | '[' | '=' | '&' | '\\' | '3' | '5' | '9' | '7' | '1' | '*' | '$',
				) => 1,
				Some('O' | 'Y') => 1,
				Some('@' | ',') if matches!(self.ascii(j + 1), Some('[' | '=' | '&' | '\\' | 'O' | 'Y')) => 1,
				_ => break,
			};
		}
		let unfinished = j >= self.cells.len()
			&& COMPARISON_SIGNS
				.iter()
				.chain(nem::SHAPES)
				.chain([&nem::UNCONTRACTED_RIGHT_ARROW, &nem::UNCONTRACTED_NOT_RIGHT_ARROW])
				.any(|sign| {
					sign.braille.len() > j - i
						&& sign.braille.chars().zip(i..j).all(|(c, k)| self.cell(k) == Cell::from_ascii(c))
				});
		if unfinished {
			let message = "the beginning of an arrow or a shape".to_string();
			self.unknown(i, j, DiagnosticCode::PartialToken, message)
		} else {
			if let Some(end) = self.other_shape_end(i) {
				j = j.max(end);
			}
			let message = "this arrow or shape is not supported here".to_string();
			self.unknown(i, j, DiagnosticCode::UnsupportedConstruct, message)
		}
	}

	fn comparison(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, sign.name);
		if sign.print == sym::EQUALS && self.context == Context::OpenQuote && self.punctuation_at(j).is_some() {
			// Example 8-19 has the equals sign so, with nothing to show it.
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as an equals sign")
					.with_node(node.id)
					.with_alternatives(&["the Greek letter kappa"]),
			);
		}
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
		// Rule 3.5.1.f: a sign of comparison anywhere inside grouping signs
		// means they do not enclose a list.
		for frame in &mut self.stack {
			frame.rules_out_list = true;
		}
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

	/// Where a shape this crate does not read ends: one with a plural ending,
	/// a change to its structure, or something inside it, and a regular
	/// polygon of any number of sides.
	fn other_shape_end(&self, i: usize) -> Option<usize> {
		let filled = matches!(self.ascii(i + 1), Some('_' | '.'));
		let mut j = i + 1 + usize::from(filled);
		if self.is_digit(j) {
			while self.is_digit(j) {
				j += 1;
			}
		} else if matches!(self.ascii(j), Some('A'..='Z' | '[')) {
			j += 1;
		} else {
			return None;
		}
		if self.ascii(j) == Some('S') {
			return Some(j + 1);
		}
		if self.at(j, "_$") || self.cell(j) == Some(nem::DOTS46) {
			// No example has more inside one than this.
			return (j..j + 12).find(|&k| self.cell(k) == Some(nem::TERMINATION)).map(|k| k + 1);
		}
		Some(j)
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

		if j >= self.cells.len() || self.context == Context::Start {
			// Spaces around the whole expression mean nothing.
			self.sink.seg(span, owner, Part::Extra, "space");
			if self.context == Context::Comparison {
				self.context = Context::ComparisonSpace;
			}
			return j;
		}
		if matches!(self.context, Context::Comparison | Context::Joined) {
			// Rule 14.8.7: the space after a comparison sign leaves the
			// level as it is.
			self.sink.seg(span, owner, Part::Extra, "space");
			self.context = Context::ComparisonSpace;
			return j;
		}
		if self.context == Context::Comma {
			// Rule 8.6.2: the space after a comma. The comma has already
			// ended the effect of any level indicator (Rule 14.8.2).
			let comma = self.top().items.last().map_or(owner, |comma| comma.id);
			self.sink.seg(span, comma, Part::Extra, "space");
			self.context = Context::CommaSpace;
			return j;
		}
		// Rule 14.8.7: a space followed by a comparison sign returns to the
		// baseline. A sign that is itself in a script has its level
		// restated between the space and the sign.
		let mut k = j;
		let mut target = Vec::new();
		while self.comparison_sign(k).is_none()
			&& let Some(step) = self.level_step(k)
		{
			target.push(step);
			k += 1;
		}
		let modified = self.modified_comparison_at(k);
		let restated = k > j && (modified || self.comparison_at(k, Context::PunctuationSpace).is_some());
		if matches!(self.context, Context::Punctuation | Context::OpenQuote | Context::Dash) && !restated {
			// Rule 8.5 has it as in print. Rule 14.8.3: it returns to the
			// baseline, if the mark was not there already, but not if it is
			// the space before an ellipsis (Rule 14.8.6).
			let mark = self.top().items.last().map_or(owner, |mark| mark.id);
			self.sink.seg(span, mark, Part::Extra, "space");
			if !self.level().is_empty() && !self.ellipsis_at(self.after_level_indicators(j)) {
				self.set_level(&[], Span::empty(span.end), Why::Space, false);
			}
			// What comes after the space after a quotation is not joined to
			// it, as a word would not be.
			if self.top().items.last().is_some_and(closes_quotation) {
				self.gap = Some((j, true));
			}
			self.context = Context::PunctuationSpace;
			return j;
		}
		self.sink.seg(span, owner, Part::Extra, "space");

		// After a function name its argument is due, and after an ellipsis an
		// operand may come, so dots 4-6, 1-3 there may be kappa.
		let owed_fits = self.owed.last().is_some_and(|owed| self.function_space_fits(owed));
		let sign = self.comparison_at(k, Context::Space);
		let mut kappa = false;
		if let Some(sign) = sign
			&& sign.print == sym::EQUALS
			&& (owed_fits || self.context == Context::Ellipsis)
		{
			let end = k + sign.braille.len();
			let (mut equals, certain) = self.equals_or_kappa(end);
			// Nothing has to follow a shape but an angle sign, and something
			// has to be on the left of an equals sign.
			let shape = owed_fits && self.owed.last().is_some_and(|o| sym::is_shape(o.name) && o.name != sym::ANGLE);
			equals |= shape && !certain;
			kappa = !equals;
			if !certain {
				let (read, other) = ("the Greek letter kappa", "an equals sign");
				let (read, other) = if equals { (other, read) } else { (read, other) };
				self.sink.diag_full(
					Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.span(k, end), format!("read as {read}"))
						.with_alternatives(&[other]),
				);
			}
		}
		if modified || (sign.is_some() && !kappa) {
			if k > j {
				self.stated = Some(k);
			}
			// "Such that" shows that the bars still open were single ones.
			let such_that = sign.is_some_and(|s| s.print == sym::SUCH_THAT);
			while such_that && self.top().may_be_single_bar() {
				self.pop_open(span.start);
			}
			self.set_level(&target, self.span(j, k), Why::BeforeComparison, false);
			while such_that && self.top().may_be_single_bar() {
				self.pop_open(span.start);
			}
			self.context = Context::Space;
			return k;
		}

		// Rule 14.8.6: the spaces before and after an ellipsis preserve the
		// level in effect. A level indicator may follow the first to give
		// the ellipsis a level of its own.
		// Next to an ellipsis in the scripts of a function name, the space
		// may be the ellipsis's, which keeps the level, or the function
		// name's (Rule 18.4.1), which ends the scripts. The name needs its
		// space, so it is read that way, and reported.
		let by_ellipsis = self.context == Context::Ellipsis || self.ellipsis_at(self.after_level_indicators(j));
		// A shape with none has no space of its own before one.
		let bare_shape = self.owed.last().is_some_and(|o| sym::is_shape(o.name) && o.depth == self.stack.len());
		let in_scripts = owed_fits && !bare_shape && !self.top().is_bar_group();
		if by_ellipsis && in_scripts {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					span,
					"read as the space after a function name and its superscript or subscript",
				)
				.with_alternatives(&[
					"a space next to the ellipsis, inside the superscript or subscript (Nemeth Rule 14.8.6)",
				]),
			);
		} else if by_ellipsis {
			// A unit may come after a blank, as it may after a numeral.
			if matches!(self.top().items.last(), Some(Node { kind: NodeKind::Operator(op), .. }) if op == sym::BLANK) {
				self.gap = Some((j, false));
			}
			self.context = if kappa { Context::KappaSpace } else { Context::Space };
			return j;
		}

		// Rule 18.4.1: the space after a function name, or after what the
		// name carries. Rule 14.8.4: it leaves the level of the name in
		// effect, and brings that level back after a superscript or
		// subscript of the name.
		if let Some(&owed) = self.owed.last()
			&& self.function_space_fits(&owed)
			&& !self.phrase_goes_on(&owed, &target, k)
		{
			while self.stack.len() > owed.depth {
				self.pop_open(span.start);
			}
			self.owed.pop();
			// If the name is in a script of another function name, the
			// space may as well be the one after that script (Rule
			// 14.8.4), back at the other name's level.
			let in_script_of_function = matches!(
				&self.stack[owed.depth - 1].kind,
				FrameKind::Script { base, .. } if takes_space(base)
			);
			if in_script_of_function {
				self.sink.diag_full(
					Diagnostic::new(
						DiagnosticCode::AmbiguousSymbol,
						span,
						format!("read as the space after {:?}, inside the superscript or subscript", owed.name),
					)
					.with_alternatives(&[
						"the space after the superscript or subscript, back at the level of the function name it belongs to",
					]),
				);
			}
			if sym::is_shape(owed.name) && owed.name != sym::ANGLE && !sym::is_circled(owed.name) && self.unit_at(j) {
				self.gap = Some((j, false));
			}
			self.context = Context::FunctionSpace;
			return j;
		}

		// Rule 14.8.3: any other space also returns to the baseline, and there
		// is a word on one side of it. In a superscript or subscript the level
		// is stated again before each part of a phrase (Example 14-107).
		let after_word = self.after_word();
		let level = self.level();
		let same_level = !level.is_empty() && target == level;
		if same_level {
			let in_script = self.top().items.last().is_some_and(ends_in_text);
			self.gap = Some((k, in_script));
			if in_script || self.word_at(k).is_some() {
				self.sink.seg(self.span(j, k), owner, Part::Extra, "level indicator");
				if target == [Step::Sub] && self.could_begin_letter(k) {
					self.sink.diag_full(
						Diagnostic::new(
							DiagnosticCode::AmbiguousSymbol,
							self.span(j, k),
							"read as the subscript indicator",
						)
						.with_alternatives(&["the English-letter indicator of a letter on the baseline"]),
					);
				}
				self.context = Context::Space;
				return k;
			}
		}
		self.set_level(&[], Span::empty(span.end), Why::Space, false);
		self.context = Context::Space;
		self.gap = Some((j, after_word));
		// Rule 17.10.2: a shape that stands for a sign of comparison or a word
		// is spaced as that would be.
		let omission = self.shape_at(j).is_some_and(|sign| sign.print != sym::ANGLE && !sym::is_circled(sign.print));
		if !after_word && !omission && !self.quotation_or_dash_at(j) && self.word_at(j).is_none() {
			self.sink.diag(
				DiagnosticCode::SignificantSpace,
				span,
				"only the spaces around comparison signs and words, after punctuation, and after function names are \
				 understood; this one was passed over",
			);
		}
		j
	}

	/// Where the letters that begin at `i`, with their capitalization
	/// indicators, end.
	fn letters_end(&self, mut i: usize) -> usize {
		loop {
			let at = i + usize::from(self.cell(i) == Some(nem::DOT6));
			if self.cell(at).and_then(letters::cell_letter).is_none() {
				return i;
			}
			i = at + 1;
		}
	}

	/// The first cell at or after `i` that is not a level indicator.
	fn after_level_indicators(&self, mut i: usize) -> usize {
		while self.level_step(i).is_some() || self.cell(i) == Some(nem::DOT5) {
			i += 1;
		}
		i
	}

	/// True if exactly three dot 3s begin at `i`, or a long dash, which is
	/// spaced alike.
	fn ellipsis_at(&self, i: usize) -> bool {
		let long_dash = nem::LONG_DASH.braille.len();
		self.hyphens_at(i, long_dash + 1) == long_dash
			|| (i..i + 3).all(|k| self.cell(k) == Some(nem::DOT3)) && self.cell(i + 3) != Some(nem::DOT3)
	}

	fn factorial(&mut self, i: usize) -> usize {
		let span = self.span(i, i + 1);
		let node = self.sink.node(NodeKind::Operator(sym::FACTORIAL.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, "factorial sign");
		self.push_item(node);
		self.context = Context::Other;
		i + 1
	}

	/// Dot 3: primes straight after what they mark (Rule 23.16), and
	/// otherwise, three of them, an ellipsis (Rule 8.8).
	fn dots_3(&mut self, i: usize) -> usize {
		let mut j = i;
		while self.cell(j) == Some(nem::DOT3) {
			j += 1;
		}
		// After the operand with no space between: a level indicator may
		// come between, as in `x;a"'` (Example 14-129).
		let mut k = i;
		while k > 0 && matches!(self.ascii(k - 1), Some('"' | '^' | ';')) {
			k -= 1;
		}
		let follows_operand = k > 0
			&& !self.is_blank(k - 1)
			&& self.context == Context::Other
			&& self.top().items.last().is_some_and(|last| !matches!(last.kind, NodeKind::Operator(_)));
		// A blank may have primes too, with no space (Example 8-62).
		let follows_blank = self.context == Context::Ellipsis
			&& matches!(self.top().items.last(), Some(Node { kind: NodeKind::Operator(op), .. }) if op == sym::BLANK);
		let follows_operand = follows_operand || follows_blank;
		if follows_operand {
			return self.primes(i, j);
		}
		if j - i != 3 {
			// Primes with nothing before them to mark: kept as signs.
			for k in i..j {
				let span = self.span(k, k + 1);
				let node = self.sink.node(NodeKind::Operator(sym::PRIME.to_string()), span);
				self.sink.seg(span, node.id, Part::Atom, "prime");
				self.push_item(node);
			}
			self.context = Context::Other;
			return j;
		}
		self.left_out(i, j, sym::ELLIPSIS, "ellipsis")
	}

	/// The general omission symbol. It is spaced as what it replaces is, so
	/// after an operand it would be a sign of operation or comparison.
	fn omission(&mut self, i: usize) -> usize {
		let j = i + nem::OMISSION.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(nem::OMISSION.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, nem::OMISSION.name);
		if ends_operand(&self.top().items) {
			let message = "read as a question mark after an operand, where it looks like punctuation";
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, message)
					.with_node(node.id)
					.with_alternatives(&["a sign, or part of a numeral, that was left out (Nemeth Rule 11.1)"]),
			);
			self.stack.iter_mut().for_each(|frame| frame.rules_out_list = true);
		}
		self.push_item(node);
		self.context = Context::Other;
		j
	}

	/// An ellipsis or a long dash.
	fn left_out(&mut self, i: usize, j: usize, sign: &str, label: &'static str) -> usize {
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(sign.to_string()), span);
		let id = node.id;
		self.sink.seg(span, id, Part::Atom, label);
		// Rule 8.8.1: an ellipsis is spaced, except from a sign that applies
		// to it, which here is an opening grouping sign or indicator, a
		// comma, or a level indicator (Rule 8.8.2).
		let applies = matches!(
			self.context,
			Context::Start
				| Context::Space
				| Context::ComparisonSpace
				| Context::CommaSpace
				| Context::PunctuationSpace
				| Context::OpenQuote
				| Context::Dash
				| Context::Open
		) || matches!(self.cell(i.wrapping_sub(1)), Some(c) if c == nem::CONTRACTED_COMMA || c == nem::DOT5 || self.level_step(i - 1).is_some())
			|| self.top().items.is_empty();
		if !applies {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::MissingSpace,
					Span::empty(span.start),
					format!("a space is left before this {label} (Nemeth Rules 8.8.1 and 11.1.4)"),
				)
				.with_node(id),
			);
		}
		self.push_item(node);
		self.context = Context::Ellipsis;
		j
	}

	/// Primes on the item before them (Rule 23.16). In the tree they begin
	/// its superscript, which a superscript indicator may then continue
	/// (Rule 14.12.2).
	fn primes(&mut self, i: usize, j: usize) -> usize {
		let depth = self.stack.len() - 1;
		let fits =
			self.stack.last().and_then(|frame| frame.items.last()).is_some_and(|base| self.sink.can_wrap(base, depth));
		let base = if fits { self.top().items.pop() } else { None };
		let mut primes = Vec::new();
		for k in i..j {
			let span = self.span(k, k + 1);
			let node = self.sink.node(NodeKind::Operator(sym::PRIME.to_string()), span);
			self.sink.seg(span, node.id, Part::Atom, "prime");
			primes.push(node);
		}
		let Some(base) = base else {
			self.sink.diag(DiagnosticCode::NestingTooDeep, self.span(i, j), "these primes are nested too deeply");
			self.top().items.extend(primes);
			self.context = Context::Other;
			return j;
		};
		let row = self.sink.node(NodeKind::Row(primes), self.span(i, j));
		let whole = Span::new(self.sink.span(base.id).start, self.span(i, j).end);
		let letter = matches!(&base.kind, NodeKind::Identifier(_));
		// Primes after a script, back on the baseline, mark the whole
		// scripted expression: primes on its base come before its scripts
		// (Rule 14.12.2, Example 14-129).
		let kind = NodeKind::Scripts { base: Box::new(base), sub: None, sup: Some(Box::new(row)), open: None };
		let scripts = self.sink.node(kind, whole);
		self.push_item(scripts);
		let frame = self.top();
		// Rule 14.6: a letter modified by primes still takes a numeric
		// subscript without an indicator (Example 14-39).
		frame.after_letter = letter;
		frame.after_numeric_subscript = true;
		self.context = Context::Other;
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
		let letter_position = matches!(
			self.context,
			Context::Start
				| Context::Space
				| Context::ComparisonSpace
				| Context::Open
				| Context::CommaSpace
				| Context::PunctuationSpace
				| Context::FunctionSpace
				| Context::OpenQuote
				| Context::Dash
		);
		if self.cell(i) == Some(nem::SUBSCRIPT) && letter_position {
			let letter = if self.cell(i + 1) == Some(nem::DOT6) { i + 2 } else { i + 1 };
			// A single letter is followed by a space or by punctuation. If
			// the level changes straight after the letter, this cell is a
			// subscript indicator with nothing before it: a left subscript
			// (Rule 14.5).
			let single = !matches!(self.cell(letter + 1), Some(nem::SUPERSCRIPT | nem::SUBSCRIPT | nem::DOT5));
			if single && self.cell(letter).and_then(letters::cell_letter).is_some() {
				let owner = self.top().id;
				self.sink.seg(self.span(i, i + 1), owner, Part::Extra, "English-letter indicator");
				if self.context == Context::FunctionSpace {
					self.sink.diag(
						DiagnosticCode::MisplacedIndicator,
						self.span(i, i + 1),
						"the English-letter indicator is not used with a letter that follows a function name \
						 or a shape (Nemeth Rules 6.4.2 and 6.4.3)",
					);
				}
				self.letters_until = self.letters_end(i + 1);
				return i + 1;
			}
		}

		let mut j = i;
		let mut target = Vec::new();
		while let Some(step) = self.level_step(j) {
			target.push(step);
			j += 1;
		}
		let punctuation = self.punctuation_at(j).is_some();
		// Rule 15.7: so it is before the multipurpose indicator.
		let modifies = self.cell(j) == Some(nem::DOT5) && self.announces(j);
		let why = if (punctuation || modifies) && self.level() == target {
			Why::Space
		} else {
			Why::Indicator { operand_follows: self.operand_follows(j) }
		};
		self.set_level(&target, self.span(i, j), why, after_numeric_subscript);
		self.context = Context::Other;
		self.stated = Some(j);
		j
	}

	/// True if the cell at `i` can begin an operand: it is not the end, a
	/// space, a sign of operation or comparison, or something that closes or
	/// divides a construct.
	fn operand_follows(&self, i: usize) -> bool {
		let Some(c) = self.ascii(i) else { return false };
		if self.is_blank(i)
			|| self.punctuation_at(i).is_some()
			|| self.sign_at(i, OPERATION_SIGNS).is_some()
			|| self.sign_at(i, COMPARISON_SIGNS).is_some()
			|| self.close_sign_at(i)
		{
			return false;
		}
		match c {
			'/' | '#' | ']' | '"' | '^' | ';' | '[' => false,
			// Complex fraction lines and closing indicators, the
			// terminator of a nested radical, and a comma before its space.
			',' | '.' | '_' => {
				let mut j = i;
				while matches!(self.ascii(j), Some(',' | '.' | '_')) {
					j += 1;
				}
				let comma = c == ',' && j == i + 1 && self.is_blank(j);
				!comma && !matches!(self.ascii(j), Some('/' | '#' | ']') | None)
			}
			_ => true,
		}
	}

	fn dot_5(&mut self, i: usize) -> usize {
		let span = self.span(i, i + 1);
		let from = self.sink.mark();
		if self.stated == Some(i) && !self.level().is_empty() && self.announces(i) {
			// Rule 15.7: straight after a level indicator it does not return
			// to the baseline.
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, "multipurpose indicator");
			self.mark(i, from, false);
			return i + 1;
		}
		// Rule 24.1.f: two comparison signs printed side by side are joined
		// by the multipurpose indicator.
		if self.context == Context::Comparison && self.comparison_at(i + 1, Context::Joined).is_some() {
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, "multipurpose indicator");
			self.context = Context::Joined;
			return i + 1;
		}
		// Rule 24.1.i: a right and a left vertical bar are kept apart by the
		// multipurpose indicator. In a script dot 5 is the baseline
		// indicator.
		let between_bars = i > 0 && self.at(i - 1, nem::BAR.braille) && self.at(i + 1, nem::BAR.braille);
		if between_bars && self.level().is_empty() {
			let frame = self.top();
			let owner = frame.id;
			let after_pair = frame.items.last().is_some_and(is_bar_group);
			self.sink.seg(span, owner, Part::Extra, "multipurpose indicator");
			if !after_pair {
				self.sink.diag(
					DiagnosticCode::UnsupportedConstruct,
					span,
					"vertical bars of different lengths or weights side by side (Nemeth Rule 24.1.i) are not supported",
				);
			}
			self.context = Context::BetweenBars;
			return i + 1;
		}
		// Otherwise it is the baseline indicator (Rule 14), or, when the
		// baseline is already in effect, the multipurpose indicator
		// (Rule 24), which only keeps its neighbours apart or comes before an
		// expression with something over or under it.
		let baseline = !self.level().is_empty();
		let why = Why::Indicator { operand_follows: self.operand_follows(i + 1) };
		self.set_level(&[], span, why, false);
		self.mark(i, from, baseline);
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
			if !is_script && !self.top().may_be_single_bar() {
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
			let displaced = matches!(&self.top().kind, FrameKind::Script { base: base @ Node { kind: NodeKind::Scripts { .. }, .. }, .. }
				if !is_left_script(base));
			let left_of_next = displaced && why == (Why::Indicator { operand_follows: true });
			if left_of_next {
				let frame = self.top();
				let (id, start) = (frame.id, frame.content_start);
				self.sink.diag_full(
					Diagnostic::new(
						DiagnosticCode::AmbiguousSymbol,
						Span::new(start.min(span.start), span.start),
						"read as a left superscript or subscript of what follows (Nemeth Rule 14.5.2)",
					)
					.with_node(id)
					.with_alternatives(&[
						"a superscript or subscript placed after the scripts before it (Nemeth Rule 14.11.2)",
					]),
				);
			}
			self.pop_open(span.start);
			if left_of_next {
				self.detach_script(span.start);
			}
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

		let spans = self.step_spans(span, target.len(), reached);
		for (k, &step) in target[reached..].iter().enumerate() {
			let simultaneous = k == 0 && (left_script || continues_scripts);
			if !self.push_script(step, simultaneous, span) {
				let owner = self.top().id;
				self.sink.seg(Span::new(spans[k].start, span.end), owner, Part::Extra, "level indicator");
				self.sink.diag(
					DiagnosticCode::NestingTooDeep,
					span,
					"scripts are nested too deeply; this indicator was passed over",
				);
				return;
			}
			let (slot, label) = match step {
				Step::Sub => (Slot::Subscript, "subscript indicator"),
				Step::Sup => (Slot::Superscript, "superscript indicator"),
			};
			let owner = self.top().id;
			if !spans[k].is_empty() {
				self.sink.seg(spans[k], owner, Part::Before(slot), label);
			}
		}
	}

	/// The part of the level indicator at `span` that each new level is
	/// begun by: for `levels` levels, the first `reached` of which were in
	/// effect, a cell each, and those that state what was in effect with the
	/// first.
	fn step_spans(&self, span: Span, levels: usize, reached: usize) -> Vec<Span> {
		let begins = self.cells.partition_point(|(_, cell)| cell.start < span.start);
		let ends = self.cells.partition_point(|(_, cell)| cell.end <= span.end);
		let new = levels - reached;
		if ends < begins + levels {
			// It is not a level indicator that spells all of them.
			return (0..new).map(|k| if k + 1 == new { span } else { Span::empty(span.start) }).collect();
		}
		let last = ends - new;
		(0..new)
			.map(|k| {
				let start = if k == 0 { span.start } else { self.cells[last + k].1.start };
				Span::new(start, if k + 1 == new { span.end } else { self.cells[last + k].1.end })
			})
			.collect()
	}

	/// Takes the script that was just finished off the scripts it was put on.
	/// It is then a left script of what comes next.
	fn detach_script(&mut self, end: usize) {
		let Some(Node { id, kind: NodeKind::Scripts { base, sub, sup, open } }) = self.top().items.pop() else {
			return;
		};
		let start = self.sink.span(base.id).end;
		self.push_item(*base);
		let base = Box::new(self.sink.empty_row(start));
		let node =
			self.sink.node_with(id, NodeKind::Scripts { base, sub, sup, open }, Span::new(start, end.max(start)));
		self.push_item(node);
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
					// A superscript goes on after the primes that begin it.
					Step::Sup => sup.as_deref().is_none_or(is_primes),
				},
				_ => false,
			};
			if free {
				if let Some(Node { id, kind: NodeKind::Scripts { base, sub, sup, .. } }) = self.top().items.pop() {
					// Rule 14.12.2: primes come before the subscript, so a
					// superscript of primes alone may come first.
					if step == Step::Sub && !sup.as_deref().is_some_and(is_primes) {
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
				// A bar with scripts is "evaluated at".
				if op != sym::BAR
					&& matches!(
						operator_class(op),
						OperatorClass::Sign
							| OperatorClass::Operation
							| OperatorClass::Comparison
							| OperatorClass::Separator
							| OperatorClass::OpenQuote
					)
		);
		let after_left = self.top().items.last().is_some_and(is_left_script);
		let begins = matches!(self.context, Context::Modifies | Context::FunctionSpace) && !simultaneous;
		if after_sign || after_left || begins || self.top().items.is_empty() {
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
			FrameKind::Modifier(reading) => {
				return self.build_modified(*reading, row, closed, Span::new(frame.start, end.max(frame.start)));
			}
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
					Step::Sup => match sup {
						Some(Node { id, kind: NodeKind::Row(mut primes) }) => {
							let start = self.sink.span(id).start;
							if let NodeKind::Row(rest) = row.kind {
								primes.extend(rest);
							}
							(sub, Some(self.sink.node_with(id, NodeKind::Row(primes), Span::new(start, content_end))))
						}
						_ => (sub, Some(row)),
					},
				};
				NodeKind::Scripts { base: Box::new(base), sub: sub.map(Box::new), sup: sup.map(Box::new), open: None }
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
		let Some(mut frame) = self.stack.pop() else { return };
		if frame.is_bar_group() {
			let sign = Span::new(frame.start, frame.content_start);
			if !self.finishing || frame.after_operand {
				// Something around the bar ends first, or the input does
				// and the bar comes after an operand, so it was not one of
				// a pair: it and what follows it are items of the row it is
				// in.
				self.sink.set_part(frame.bar_segment, Part::Atom, nem::BAR.name);
				let bar = self.sink.node_with(frame.id, NodeKind::Operator(sym::BAR.to_string()), sign);
				if self.finishing {
					self.sink.diag_full(may_open(bar.id, sign));
				}
				if !matches!(self.top().kind, FrameKind::Group { .. }) {
					// Its commas are not in grouping signs after all.
					for &(span, _) in frame.item_numerals.iter().filter(|(_, indicator)| !indicator) {
						self.sink.diag(
							DiagnosticCode::MissingIndicator,
							span,
							"a numeral at the start or after a space takes the numeric indicator (Nemeth Rule 3.3.1)",
						);
					}
				}
				let outer = self.top();
				let before = outer.items.len() + 1;
				outer.markers.extend(frame.markers.drain(..).map(|marker| marker.moved(before)));
				outer.items.push(bar);
				outer.items.append(&mut frame.items);
				outer.item_numerals.append(&mut frame.item_numerals);
				outer.commas += frame.commas;
				return;
			}
		}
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
		self.settle_quotes();
		for owed in std::mem::take(&mut self.owed).into_iter().rev() {
			self.function_name_without_space(owed);
		}
		for span in std::mem::take(&mut self.announced) {
			let message = "this multipurpose indicator comes before an expression with something over or under it (Nemeth \
			               Rule 15.2.1), and that has not come yet";
			self.sink.diag(DiagnosticCode::PartialToken, span, message);
		}
		let end = self.text.len();
		self.finishing = true;
		while self.stack.len() > 1 {
			self.pop_open(end);
		}
		let mut root = match self.stack.pop() {
			Some(frame) => {
				let id = frame.id;
				self.sink.node_with(id, NodeKind::Row(frame.items), Span::new(0, end))
			}
			None => self.sink.node(NodeKind::Row(Vec::new()), Span::new(0, end)),
		};
		join(&mut root, &mut self.sink, 1);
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
		// A vertical bar pairs only with another.
		let bar = sign.print == sym::BAR;
		let partner = |f: &Frame| matches!(f.kind, FrameKind::Group { .. }) && f.is_bar_group() == bar;
		match self.stack.iter().rposition(partner) {
			Some(index) => {
				self.unwind_to(index, span);
				if let Some(frame) = self.stack.pop() {
					self.sink.seg(span, frame.id, Part::Close, sign.name);
					self.check_item_numerals(&frame);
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

	/// A vertical bar, whose one cell is both the left sign and the right
	/// one. See [`crate::bars`].
	fn bar(&mut self, i: usize) -> usize {
		// A function name and its space, and the multipurpose indicator of
		// Rule 24.1.i, are followed by a left bar.
		let left = matches!(self.context, Context::FunctionSpace | Context::BetweenBars);
		let after_operand = self.context != Context::FunctionSpace && ends_operand(&self.top().items);
		let frame = self.top();
		if after_operand && !left && frame.is_bar_group() {
			return self.close_group(i, &nem::BAR);
		}
		if after_operand && self.level_step(i + 1).is_some() {
			// What is between two bars does not begin with a script, so this
			// bar carries it (Examples 19-28, 19-29, and 24-22).
			let span = self.span(i, i + 1);
			let node = self.sink.node(NodeKind::Operator(sym::BAR.to_string()), span);
			self.sink.seg(span, node.id, Part::Atom, nem::BAR.name);
			self.push_item(node);
			self.context = Context::Other;
			return i + 1;
		}
		let frame = self.top();
		if after_operand && could_pair_otherwise(&frame.items) {
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.span(i, i + 1), "read as a left vertical bar")
					.with_alternatives(&["a right vertical bar, with the bars before it paired differently"]),
			);
		}
		let segment = self.sink.mark();
		let height = self.stack.len();
		let j = self.open_group(i, &nem::BAR);
		if self.stack.len() > height {
			let frame = self.top();
			frame.bar_segment = segment;
			frame.after_operand = after_operand;
		}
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
		frame.markers.clear();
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
		let numeral_follows = self.is_digit(i + 1) || (self.cell(i + 1) == Some(nem::DOTS46) && self.digits_at(i + 2));
		let span = self.span(i, i + 1);
		if self.context.wants_numeric_indicator() || (self.context == Context::Unknown && numeral_follows) {
			// Rule 3.3.1.
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, "numeric indicator");
			if i + 1 >= self.cells.len() {
				self.sink.diag(DiagnosticCode::PartialToken, span, "a numeric indicator with no numeral after it yet");
			} else if self.cell(i + 1).and_then(letters::cell_letter).is_some() {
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
			} else if self.begins_group_item() {
				self.top().item_numerals.push((span, true));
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
			frame.markers.clear();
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

	fn open_index(&mut self, i: usize, j: usize, order: usize) -> usize {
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
		let innermost = self.stack.iter().rposition(|f| {
			matches!(
				f.kind,
				FrameKind::Modifier(_) | FrameKind::Radical { order: 0, .. } | FrameKind::RadicalIndex { order: 0 }
			)
		});
		if order == 0
			&& let Some(index) = innermost
			&& matches!(self.stack[index].kind, FrameKind::Modifier(_))
		{
			return self.end_modified(i, index);
		}
		let span = self.span(i, j);
		let is_radical = |f: &Frame, exact: bool| match f.kind {
			FrameKind::Radical { order: o, .. } | FrameKind::RadicalIndex { order: o } => !exact || o == order,
			_ => false,
		};
		let exact = self.stack.iter().rposition(|f| is_radical(f, true));
		let Some(index) = exact.or_else(|| self.stack.iter().rposition(|f| is_radical(f, false))) else {
			let message = "a termination indicator with nothing open for it to end".to_string();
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
		if self.digits_at(i + 1) {
			return self.number(i, after_letter);
		}
		if self.at(i, nem::NABLA.braille) {
			let j = self.sign_identifier(i, &nem::NABLA);
			if self.sign_ends_at(j)
				&& let Some(node) = self.top().items.last().map(|del| del.id)
			{
				self.sink.diag_full(
					Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.span(i, j), "read as del")
						.with_node(node)
						.with_alternatives(&["an inverted triangle that stands for something omitted"]),
				);
			}
			return j;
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
		if let Some(letter) = self.cell(at).and_then(|c| letters::cell_greek(c, capital)) {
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

	/// Dot 6: capitalization indicator, part of a complex-fraction
	/// indicator, or a comma. (A comma between the digits of a numeral was
	/// read with the numeral.)
	fn dot_6(&mut self, i: usize) -> usize {
		if self.at(i, nem::INFINITY.braille) {
			return self.sign_identifier(i, &nem::INFINITY);
		}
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
			&& let Some(letter) = self.cell(j).and_then(letters::cell_letter)
		{
			return self.letter(i, j + 1, letter.to_ascii_uppercase(), "capital letter");
		}
		// At the end of the input, dot 6 may be any of these with the rest
		// still to come. It is taken for a comma only where a comma could
		// stand: alone, and after something that can end an item.
		let after_item = self.top().items.last().is_some_and(|last| match &last.kind {
			NodeKind::Operator(op) => matches!(
				operator_class(op),
				OperatorClass::Close | OperatorClass::Other | OperatorClass::Postfix | OperatorClass::Ellipsis
			),
			_ => true,
		});
		if j >= self.cells.len() && (j > i + 1 || !after_item) {
			let message = "dot 6 begins a sign that is not finished yet".to_string();
			return self.unknown(i, j, DiagnosticCode::PartialToken, message);
		}
		// Rule 8.6.
		self.comma(i)
	}
}

fn describe(cell: Cell) -> String {
	format!("{} (dots {})", cell.to_unicode(), cell.dots())
}

/// The cells of a sign of comparison.
fn sign_braille(print: &str) -> &'static str {
	COMPARISON_SIGNS.iter().find(|sign| sign.print == print).map_or("", |sign| sign.braille)
}

/// True if `node` is a function name or a shape, or one with scripts or
/// limits: something with a space after it that keeps the level (Rule
/// 14.8.4).
fn takes_space(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Identifier(name) => sym::is_function_name(name) || sym::is_shape(name),
		NodeKind::Scripts { base, .. } | NodeKind::Modified { base, .. } => takes_space(base),
		_ => false,
	}
}
