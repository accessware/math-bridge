//! Tree to Nemeth.
//!
//! Rendering happens in two steps.
//!
//! 1. [`Linearizer`] flattens the tree into [`Token`]s: one per sign, each
//!    tagged with the level (baseline, superscript, subscript of a
//!    superscript, ...) at which it is written. This step decides everything
//!    that depends on structure: which fraction indicators a fraction takes,
//!    how many order-of-radical indicators a radical needs, and whether a
//!    subscript may be written without its indicator.
//! 2. [`emit`] writes the tokens out and adds what depends on neighbours:
//!    level indicators where the level changes, the numeric indicator, the
//!    multipurpose indicator, the English-letter indicator, and the spaces
//!    around comparison signs.
//!
//! Rule numbers refer to the Nemeth Code 2022; see `docs/coverage.md`.

use std::collections::HashMap;

use super::{
	Step,
	symbols::{self as nem, COMPARISON_SIGNS, GROUPING_SIGNS, OPERATION_SIGNS, Sign, sign_for},
};
use crate::{
	Notation, Options, Rendered, Unclosed,
	braille::{BrailleEncoding, Cell},
	diag::DiagnosticCode,
	map::Part,
	sink::Writer,
	symbols::{self as sym, OperatorClass, is_plain_number, operator_class, single_char},
	tree::{Node, NodeId, NodeKind, Slot},
};

/// A level, as an index into [`Levels`]. Equal levels have equal ids.
type LevelId = usize;

const BASELINE: LevelId = 0;

/// Every level the expression uses. Entry 0 is the baseline; every other
/// entry records its parent level and the last step taken to reach it.
struct Levels {
	nodes: Vec<(LevelId, Step)>,
	children: HashMap<(LevelId, Step), LevelId>,
}

impl Levels {
	fn new() -> Self {
		// The baseline's own entry is never read.
		Levels { nodes: vec![(BASELINE, Step::Sup)], children: HashMap::new() }
	}

	fn child(&mut self, parent: LevelId, step: Step) -> LevelId {
		if let Some(&id) = self.children.get(&(parent, step)) {
			return id;
		}
		let id = self.nodes.len();
		self.nodes.push((parent, step));
		self.children.insert((parent, step), id);
		id
	}

	fn parent(&self, level: LevelId) -> LevelId {
		self.nodes[level].0
	}

	/// The indicator that states `level`. Indicators are absolute: each one
	/// spells out the whole path from the baseline (Rule 14.4).
	fn indicator(&self, level: LevelId) -> Vec<Cell> {
		if level == BASELINE {
			return vec![nem::DOT5];
		}
		let mut cells = Vec::new();
		let mut at = level;
		while at != BASELINE {
			let (parent, step) = self.nodes[at];
			cells.push(match step {
				Step::Sup => nem::SUPERSCRIPT,
				Step::Sub => nem::SUBSCRIPT,
			});
			at = parent;
		}
		cells.reverse();
		cells
	}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
	Number,
	/// A numeric subscript written without the subscript indicator
	/// (Rule 14.6). It does not change the level in effect.
	NumericSubscript,
	Letter {
		english: bool,
	},
	/// `+ − ± ∓`
	Sign,
	/// `× ⋅ ÷ /`
	Operation,
	Comparison,
	OpenGroup,
	CloseGroup,
	/// A fraction or radical indicator.
	Indicator,
	/// Braille the parser did not understand, written back as it was.
	Raw,
	/// Not a sign: a script begins here, at this token's level.
	Enter(Slot),
	/// Not a sign: the level must be stated here even if it is already in
	/// effect (Rule 14.11.2).
	Restate,
}

struct Token {
	kind: Kind,
	cells: Vec<Cell>,
	level: LevelId,
	node: NodeId,
	part: Part,
	label: &'static str,
}

fn cells(ascii: &str) -> Vec<Cell> {
	ascii.chars().filter_map(Cell::from_ascii).collect()
}

fn is_whole_number(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Number(t) if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
}

/// True if a fraction part is a whole number, or has not been written yet.
fn whole_or_absent(part: Option<&Node>) -> bool {
	match part.map(|p| p.row_items()) {
		None => true,
		Some(Some([])) => true,
		Some(Some([only])) => is_whole_number(only),
		Some(_) => false,
	}
}

/// How complex a fraction is: 0 for a simple fraction, 1 for a complex one,
/// 2 for a hypercomplex one, and so on.
///
/// Rule 13.1: a simple fraction has no fractions in its numerator or
/// denominator "except possibly at the superscript or subscript level".
/// Rule 13.5 and 13.7: a complex fraction contains a simple one, and a
/// hypercomplex fraction contains a complex one, with the same exception.
/// Example 13-25 shows that a fraction written with a slash counts too.
fn fraction_order(node: &Node, budget: usize) -> usize {
	let NodeKind::Fraction { numerator, denominator, .. } = &node.kind else { return 0 };
	[Some(numerator.as_ref()), denominator.as_deref()]
		.into_iter()
		.flatten()
		.filter_map(|part| contained_order(part, budget))
		.max()
		.map_or(0, |inner| inner + 1)
}

/// The highest order among the fractions written inside `node` and not at a
/// script level, if there are any.
fn contained_order(node: &Node, budget: usize) -> Option<usize> {
	let budget = budget.checked_sub(1)?;
	match &node.kind {
		NodeKind::Fraction { .. } => Some(fraction_order(node, budget)),
		NodeKind::Operator(op) if op == sym::SLASH => Some(0),
		NodeKind::Row(items) => items.iter().filter_map(|n| contained_order(n, budget)).max(),
		NodeKind::Group { body, .. } => contained_order(body, budget),
		NodeKind::Radical { index, radicand, .. } => {
			index.iter().map(|i| i.as_ref()).chain([radicand.as_ref()]).filter_map(|n| contained_order(n, budget)).max()
		}
		// The scripts themselves are at another level and do not count.
		NodeKind::Scripts { base, .. } => contained_order(base, budget),
		_ => None,
	}
}

struct Linearizer {
	tokens: Vec<Token>,
	levels: Levels,
	problems: Vec<(DiagnosticCode, NodeId, String)>,
	close_unclosed: bool,
	max_height: usize,
}

impl Linearizer {
	fn push(&mut self, kind: Kind, cells: Vec<Cell>, level: LevelId, node: NodeId, part: Part, label: &'static str) {
		self.tokens.push(Token { kind, cells, level, node, part, label });
	}

	fn sign(&mut self, kind: Kind, sign: &Sign, level: LevelId, node: NodeId, part: Part) {
		self.push(kind, cells(sign.braille), level, node, part, sign.name);
	}

	fn unsupported(&mut self, node: &Node, what: String) {
		self.problems.push((DiagnosticCode::NotRepresentable, node.id, what));
	}

	/// A child slot, which should be a row.
	fn slot(&mut self, slot: &Node, level: LevelId, radicals: usize, height: usize) {
		match slot.row_items() {
			Some(items) => self.row(items, level, radicals, height + 1),
			None => self.node(slot, None, level, radicals, height),
		}
	}

	fn row(&mut self, items: &[Node], level: LevelId, radicals: usize, height: usize) {
		for (i, item) in items.iter().enumerate() {
			let previous = i.checked_sub(1).map(|j| &items[j]);
			self.node(item, previous, level, radicals, height);
		}
	}

	/// `previous` is the item before `node` in its row, `radicals` the number
	/// of radicals `node` is inside, and `height` how deep in the tree it is.
	fn node(&mut self, node: &Node, previous: Option<&Node>, level: LevelId, radicals: usize, height: usize) {
		if height > self.max_height {
			self.problems.push((
				DiagnosticCode::NestingTooDeep,
				node.id,
				"this part of the tree is nested too deeply and was left out".to_string(),
			));
			return;
		}
		match &node.kind {
			NodeKind::Row(items) => self.row(items, level, radicals, height + 1),
			NodeKind::Number(text) => {
				if is_plain_number(text) {
					let cells =
						text.bytes().map(|b| if b == b'.' { nem::DOTS46 } else { nem::digit_cell(b) }).collect();
					self.push(Kind::Number, cells, level, node.id, Part::Char(0), "digit");
				} else {
					self.unsupported(node, format!("the numeral {text:?} is not plain digits and was left out"));
				}
			}
			NodeKind::Identifier(text) => match single_char(text).and_then(nem::letter_spelling) {
				Some(spelling) => {
					// Rule 6.2 (Greek-letter indicator) and Rule 5
					// (capitalization indicator), in that order.
					let mut cells = Vec::with_capacity(3);
					if spelling.greek {
						cells.push(nem::DOTS46);
					}
					if spelling.capital {
						cells.push(nem::DOT6);
					}
					cells.push(spelling.cell);
					let label = if spelling.greek { "Greek letter" } else { "letter" };
					self.push(Kind::Letter { english: !spelling.greek }, cells, level, node.id, Part::Atom, label);
				}
				None => {
					self.unsupported(node, format!("{text:?} is not a single English or Greek letter and was left out"))
				}
			},
			NodeKind::Operator(op) => self.operator(node, op, level),
			NodeKind::Group { open, body, close } => {
				match sign_for(GROUPING_SIGNS, open) {
					Some(sign) => self.sign(Kind::OpenGroup, sign, level, node.id, Part::Open),
					None => self.unsupported(node, format!("the delimiter {open:?} is not supported and was left out")),
				}
				self.slot(body, level, radicals, height + 1);
				if let Some(close) = close {
					match sign_for(GROUPING_SIGNS, close) {
						Some(sign) => self.sign(Kind::CloseGroup, sign, level, node.id, Part::Close),
						None => {
							self.unsupported(node, format!("the delimiter {close:?} is not supported and was left out"))
						}
					}
				}
			}
			NodeKind::Fraction { numerator, denominator, closed } => {
				// Rule 13.4: a whole number followed by a fraction of whole
				// numbers is a mixed number, and its fraction takes the
				// mixed-number indicators. Parts not typed yet do not rule
				// that out.
				let mixed = previous.is_some_and(is_whole_number)
					&& whole_or_absent(Some(numerator))
					&& whole_or_absent(denominator.as_deref());
				// Rule 13.6, 13.8: one dot 6 before each indicator and the
				// fraction line for every order of complexity.
				let prefix =
					if mixed { vec![nem::DOTS456] } else { vec![nem::DOT6; fraction_order(node, self.max_height)] };
				let with = |cell: Cell| prefix.iter().copied().chain([cell]).collect::<Vec<_>>();
				self.push(
					Kind::Indicator,
					with(nem::FRACTION_OPEN),
					level,
					node.id,
					Part::Open,
					"opening fraction indicator",
				);
				self.slot(numerator, level, radicals, height + 1);
				if denominator.is_some() || self.close_unclosed {
					// The line inside mixed-number indicators is the plain one.
					let line = if mixed { vec![nem::FRACTION_LINE] } else { with(nem::FRACTION_LINE) };
					self.push(Kind::Indicator, line, level, node.id, Part::Before(Slot::Denominator), "fraction line");
				}
				if let Some(denominator) = denominator {
					self.slot(denominator, level, radicals, height + 1);
				}
				if *closed || self.close_unclosed {
					self.push(
						Kind::Indicator,
						with(nem::NUMERIC),
						level,
						node.id,
						Part::Close,
						"closing fraction indicator",
					);
				}
			}
			NodeKind::Radical { index, radicand, closed } => {
				// Rule 16.3: a radical inside another takes one
				// order-of-radical indicator per level of nesting, before the
				// index-of-radical indicator if there is one, otherwise
				// before the radical sign, and again before the termination
				// indicator.
				let order = vec![nem::DOTS46; radicals];
				let with = |cell: Cell| order.iter().copied().chain([cell]).collect::<Vec<_>>();
				match index {
					Some(index) => {
						// Rule 16.2.
						let open = with(nem::RADICAL_INDEX);
						self.push(Kind::Indicator, open, level, node.id, Part::Open, "index-of-radical indicator");
						self.slot(index, level, radicals + 1, height + 1);
						let part = Part::Before(Slot::Radicand);
						self.push(Kind::Indicator, vec![nem::RADICAL], level, node.id, part, "radical sign");
					}
					None => self.push(Kind::Indicator, with(nem::RADICAL), level, node.id, Part::Open, "radical sign"),
				}
				self.slot(radicand, level, radicals + 1, height + 1);
				if *closed || self.close_unclosed {
					// Rule 16.1.1.
					self.push(
						Kind::Indicator,
						with(nem::TERMINATION),
						level,
						node.id,
						Part::Close,
						"termination indicator",
					);
				}
			}
			NodeKind::Scripts { base, sub, sup } => {
				self.scripts(node, base, sub.as_deref(), sup.as_deref(), level, radicals, height)
			}
			NodeKind::Unknown { notation: Notation::Nemeth, text } => {
				let encoding = BrailleEncoding::detect(text);
				let cells: Vec<Cell> = text.chars().filter_map(|c| encoding.decode(c)).collect();
				if cells.len() < text.chars().count() {
					self.unsupported(
						node,
						format!("{text:?} contains characters that are not braille cells; they were left out"),
					);
				}
				if !cells.is_empty() {
					self.push(Kind::Raw, cells, level, node.id, Part::Atom, "unrecognized braille");
				}
			}
			NodeKind::Unknown { notation, text } => {
				self.unsupported(
					node,
					format!("{text:?} was not understood as {notation} and was left out of the braille"),
				);
			}
		}
	}

	fn operator(&mut self, node: &Node, op: &str, level: LevelId) {
		if let Some(sign) = sign_for(OPERATION_SIGNS, op) {
			let kind = if operator_class(op) == OperatorClass::Sign { Kind::Sign } else { Kind::Operation };
			self.sign(kind, sign, level, node.id, Part::Atom);
		} else if let Some(sign) = sign_for(COMPARISON_SIGNS, op) {
			self.sign(Kind::Comparison, sign, level, node.id, Part::Atom);
		} else if let Some(sign) = sign_for(GROUPING_SIGNS, op) {
			// A delimiter that is not paired into a group (Rule 19.1.2 keeps
			// unbalanced grouping signs as they are).
			let kind = if operator_class(op) == OperatorClass::Open { Kind::OpenGroup } else { Kind::CloseGroup };
			self.sign(kind, sign, level, node.id, Part::Atom);
		} else if operator_class(op) != OperatorClass::Invisible {
			self.unsupported(node, format!("the sign {op:?} is not supported and was left out"));
		}
	}

	#[allow(clippy::too_many_arguments)]
	fn scripts(
		&mut self,
		node: &Node,
		base: &Node,
		sub: Option<&Node>,
		sup: Option<&Node>,
		level: LevelId,
		radicals: usize,
		height: usize,
	) {
		match &base.kind {
			NodeKind::Row(items) => self.row(items, level, radicals, height + 2),
			_ => self.node(base, None, level, radicals, height + 1),
		}
		if matches!(base.kind, NodeKind::Scripts { .. }) {
			// Rule 14.11.2: scripts that are not simultaneous keep their
			// printed order, with the level of the base stated in between.
			self.push(Kind::Restate, Vec::new(), level, node.id, Part::Extra, "");
		}

		// Rule 14.6: a numeric subscript needs no indicator when it is a
		// right subscript of first order (so the base is on the baseline),
		// its base is a letter, and it consists of a numeral only.
		let mut sub = sub;
		let base_is_letter =
			matches!(&base.kind, NodeKind::Identifier(t) if single_char(t).and_then(nem::letter_spelling).is_some());
		if level == BASELINE
			&& base_is_letter
			&& let Some([number @ Node { kind: NodeKind::Number(text), .. }]) = sub.and_then(|s| s.row_items())
			&& is_plain_number(text)
		{
			let cells = text.bytes().map(|b| if b == b'.' { nem::DOTS46 } else { nem::digit_cell(b) }).collect();
			self.push(Kind::NumericSubscript, cells, level, number.id, Part::Char(0), "numeric subscript");
			sub = None;
		}

		// Rule 14.11.1: when both are present the subscript comes first.
		for (script, step, slot) in [(sub, Step::Sub, Slot::Subscript), (sup, Step::Sup, Slot::Superscript)] {
			if let Some(script) = script {
				let inner = self.levels.child(level, step);
				self.push(Kind::Enter(slot), Vec::new(), inner, node.id, Part::Before(slot), "");
				self.slot(script, inner, radicals, height + 1);
			}
		}
	}
}

/// What the last thing written was, as far as the numeric indicator cares
/// (Rule 3.3.1).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
	/// Nothing has been written.
	Start,
	Space,
	/// A minus sign that began the expression or followed a space.
	LeadingMinus,
	Other,
}

struct Emitter<'a> {
	w: Writer,
	encoding: BrailleEncoding,
	levels: &'a Levels,
	/// The level in effect in the braille written so far.
	level: LevelId,
	last: Last,
	/// The kind of the last sign written, if nothing was written after it.
	adjacent: Option<Kind>,
	/// The last thing written was a numeral ending in a decimal point.
	after_point: bool,
	/// A script has begun whose indicator is not written yet.
	pending: Option<(LevelId, NodeId, Slot)>,
}

fn level_label(level: LevelId) -> &'static str {
	if level == BASELINE { "baseline indicator" } else { "level indicator" }
}

impl Emitter<'_> {
	fn write(&mut self, cells: &[Cell], node: NodeId, part: Part, label: &'static str) {
		let text: String = cells.iter().map(|&c| self.encoding.encode(c)).collect();
		self.w.push(&text, node, part, label);
	}

	/// Writes the multipurpose indicator to keep two signs apart. Dot 5 only
	/// has that meaning on the baseline; anywhere else it would be read as
	/// the baseline indicator, so there the problem is reported instead.
	fn separate(&mut self, node: NodeId, what: &str) {
		if self.level == BASELINE {
			self.write(&[nem::DOT5], node, Part::Extra, "multipurpose indicator");
			self.adjacent = None;
			self.last = Last::Other;
		} else {
			self.w.diag(
				DiagnosticCode::NotRepresentable,
				node,
				format!(
					"{what} needs the multipurpose indicator, which cannot be used inside a superscript or subscript; \
					 the braille may be misread here"
				),
			);
		}
	}

	/// Rule 24.1.g: after a decimal point, the multipurpose indicator shows
	/// that what follows is not part of the numeral.
	fn guard_point(&mut self, node: NodeId) {
		if std::mem::take(&mut self.after_point) {
			self.separate(node, "a decimal point followed by something that is not a digit");
		}
	}

	fn level_indicator(&mut self, level: LevelId, node: NodeId, part: Part, label: &'static str) {
		if level == BASELINE {
			// The baseline indicator is itself a dot 5.
			self.after_point = false;
		} else {
			self.guard_point(node);
		}
		let cells = self.levels.indicator(level);
		self.write(&cells, node, part, label);
		self.level = level;
		self.last = Last::Other;
		self.adjacent = None;
	}

	/// Writes the indicator of a script that has begun.
	fn flush_pending(&mut self) {
		let Some((level, node, slot)) = self.pending.take() else { return };
		if self.level == level {
			// Two scripts in a row at the same level, the second with
			// nothing on the line before it. Without a break they would
			// read as one script.
			let parent = self.levels.parent(level);
			self.level_indicator(parent, node, Part::Extra, level_label(parent));
		}
		let label = if slot == Slot::Subscript { "subscript indicator" } else { "superscript indicator" };
		self.level_indicator(level, node, Part::Before(slot), label);
	}

	fn space(&mut self, node: NodeId) {
		self.after_point = false;
		self.write(&[Cell::BLANK], node, Part::Extra, "space");
		self.last = Last::Space;
		self.adjacent = None;
	}
}

/// Rule 6.3.1: a "single letter" takes the English-letter indicator: an
/// English letter in regular type with a space or punctuation mark (or
/// nothing) on each side. Within this crate's subset the only spaces are
/// those around comparison signs, and Rule 6.4.7 excludes a letter next to a
/// comparison sign, so the rule applies only when the whole expression is
/// one letter. Rule 6.4.8 excludes a letter touching grouping signs on both
/// sides, and Rule 6.4.9 says a grouping sign on one side only is ignored.
fn english_letter_indicator_at(tokens: &[Token]) -> Option<usize> {
	let mut found = None;
	for (i, token) in tokens.iter().enumerate() {
		match token.kind {
			Kind::OpenGroup | Kind::CloseGroup => {}
			Kind::Letter { english: true } if found.is_none() => found = Some(i),
			_ => return None,
		}
	}
	let i = found?;
	let enclosed =
		i > 0 && tokens[i - 1].kind == Kind::OpenGroup && tokens.get(i + 1).is_some_and(|t| t.kind == Kind::CloseGroup);
	(!enclosed).then_some(i)
}

/// Writes the tokens. `whole` is false if something in the tree was left
/// out of them.
fn emit(tokens: &[Token], levels: &Levels, encoding: BrailleEncoding, whole: bool) -> Writer {
	// A letter is a "single letter" by what stands around it in print. If
	// part of the expression could not be written, what remains says
	// nothing about that, and no indicator is added on the strength of it.
	let single_letter = if whole { english_letter_indicator_at(tokens) } else { None };
	let minus = cells(sign_for(OPERATION_SIGNS, sym::MINUS).map_or("", |s| s.braille));
	let mut e = Emitter {
		w: Writer::new(),
		encoding,
		levels,
		level: BASELINE,
		last: Last::Start,
		adjacent: None,
		after_point: false,
		pending: None,
	};

	for (i, t) in tokens.iter().enumerate() {
		match t.kind {
			Kind::Enter(slot) => {
				e.flush_pending();
				e.pending = Some((t.level, t.node, slot));
				continue;
			}
			Kind::Restate if t.level == BASELINE => {
				e.flush_pending();
				e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
				continue;
			}
			Kind::Restate => {
				// Rule 14.11.2 separates such scripts with the baseline
				// indicator, and says nothing of a base that is itself in a
				// script. Restating that level instead would be read as a
				// deeper level: `^` followed by `^;` is `^^;`.
				e.w.diag(
					DiagnosticCode::NotRepresentable,
					t.node,
					"a script placed after the scripts before it, on a base that is itself in a script, has no \
					 Nemeth form of its own (Rule 14.11.2 covers only the baseline); it is written as if it were \
					 directly over or under them",
				);
				continue;
			}
			_ => {}
		}

		if t.kind == Kind::Comparison {
			let side_by_side = e.adjacent == Some(Kind::Comparison)
				&& e.pending.is_none()
				&& e.level == BASELINE
				&& t.level == BASELINE;
			if side_by_side {
				// Rule 24.1.f: two comparison signs printed side by side.
				e.write(&[nem::DOT5], t.node, Part::Extra, "multipurpose indicator");
				e.adjacent = None;
				e.last = Last::Other;
			} else if !matches!(e.last, Last::Start | Last::Space) && e.adjacent != Some(Kind::OpenGroup) {
				// Rule 21.13: a space before a comparison sign, except
				// after a grouping sign. Rule 14.8.7: that space returns
				// the braille to the baseline.
				e.space(t.node);
				e.level = BASELINE;
			}
		}

		// Rule 14.9: state the level of this sign if it is not the one in
		// effect. This is also what puts a closing indicator back on the
		// level of its opening one (Rule 14.9.1), and what restates the
		// level of a comparison sign inside a script after its space.
		e.flush_pending();
		if t.level != e.level {
			e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
		}

		match t.kind {
			Kind::Number => {
				if t.cells.first().is_some_and(|&c| nem::cell_digit(c).is_some()) {
					e.after_point = false;
				} else {
					e.guard_point(t.node);
				}
				if e.last != Last::Other {
					// Rule 3.3.1: at the start, after a space, and after a
					// minus sign that is itself at the start or after a
					// space. Rule 3.4.1: nowhere else.
					e.write(&[nem::NUMERIC], t.node, Part::Extra, "numeric indicator");
				} else if e.level == BASELINE
					&& matches!(e.adjacent, Some(Kind::Letter { .. } | Kind::NumericSubscript))
				{
					// Rule 24.1.b: a numeral after a letter would otherwise
					// read as its subscript. Rule 24.1.c: likewise after a
					// numeric subscript.
					e.write(&[nem::DOT5], t.node, Part::Extra, "multipurpose indicator");
				}
			}
			Kind::Sign => {
				e.guard_point(t.node);
				if e.adjacent == Some(Kind::Sign) {
					// Rule 20.6: plus and minus signs printed side by side.
					e.separate(t.node, "a plus or minus sign directly after another");
				}
			}
			Kind::Letter { .. } => {
				e.guard_point(t.node);
				if single_letter == Some(i) {
					e.write(&[nem::SUBSCRIPT], t.node, Part::Extra, "English-letter indicator");
				}
			}
			_ => e.guard_point(t.node),
		}

		if matches!(t.kind, Kind::Number | Kind::NumericSubscript) {
			for (k, cell) in t.cells.iter().enumerate() {
				let label = if *cell == nem::DOTS46 { "decimal point" } else { t.label };
				e.write(&[*cell], t.node, Part::Char(k as u32), label);
			}
		} else {
			e.write(&t.cells, t.node, t.part, t.label);
		}

		let leading_minus = matches!(e.last, Last::Start | Last::Space) && t.kind == Kind::Sign && t.cells == minus;
		e.last = if leading_minus { Last::LeadingMinus } else { Last::Other };
		e.adjacent = Some(t.kind);
		e.after_point = matches!(t.kind, Kind::Number | Kind::NumericSubscript) && t.cells.last() == Some(&nem::DOTS46);

		if t.kind == Kind::Comparison {
			// Rule 21.13 again: a space after the sign, except before a
			// grouping sign. Nothing is written at the very end, and a
			// comparison sign that follows makes its own arrangements. This
			// space leaves the level alone (Rule 14.8.7).
			let next = tokens[i + 1..].iter().map(|n| n.kind).find(|k| !matches!(k, Kind::Enter(_) | Kind::Restate));
			if !matches!(next, None | Some(Kind::CloseGroup | Kind::Comparison)) {
				e.space(t.node);
			}
		}
	}
	e.flush_pending();
	e.w
}

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let mut lin = Linearizer {
		tokens: Vec::new(),
		levels: Levels::new(),
		problems: Vec::new(),
		close_unclosed: options.nemeth.unclosed == Unclosed::Close,
		max_height: options.limits.max_tree_height(),
	};
	match tree.row_items() {
		Some(items) => lin.row(items, BASELINE, 0, 1),
		None => lin.node(tree, None, BASELINE, 0, 1),
	}
	let mut w = emit(&lin.tokens, &lin.levels, options.nemeth.output, lin.problems.is_empty());
	for (code, node, message) in lin.problems {
		w.diag(code, node, message);
	}
	w.finish(Notation::Nemeth)
}
