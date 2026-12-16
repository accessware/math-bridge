//! Tree to Nemeth.
//!
//! Rendering happens in two steps.
//!
//! 1. [`Linearizer`] flattens the tree into [`Token`]s: one per sign, each
//!    tagged with the level (baseline, superscript, subscript of a
//!    superscript, ...) at which it is written. This step decides everything
//!    that depends on structure: which fraction indicators a fraction takes,
//!    how many order-of-radical indicators a radical needs, whether a
//!    subscript may be written without its indicator, which groups are
//!    enclosed lists, and where the space after a function name belongs.
//! 2. [`emit`] writes the tokens out and adds what depends on neighbours:
//!    level indicators where the level changes, the numeric indicator, the
//!    multipurpose indicator, the English-letter indicator, and the spaces
//!    around comparison signs, after commas, and after function names.
//!
//! Rule numbers refer to the Nemeth Code 2022; see `docs/coverage.md`.

use std::collections::HashMap;

use super::{
	Step,
	symbols::{
		self as nem, COMPARISON_SIGNS, GROUPING_SIGNS, OPERATION_SIGNS, PREFIX_SIGNS, PUNCTUATION, Sign, delimiter_for,
		sign_for,
	},
};
use crate::{
	Notation, Options, Rendered, Unclosed,
	bars::{Place, ends_operand, is_bar_group},
	braille::{BrailleEncoding, Cell},
	diag::{Diagnostic, DiagnosticCode},
	double_bars,
	faces::{self, Face},
	letters,
	map::Part,
	modified::{bars, compounds, core_sign, is_accent, is_modified_numeral, layers, only_sign},
	notations::read_back::{Notices, read_back},
	sink::Writer,
	symbols::{
		self as sym, OperatorClass, is_function_name, is_grouped_number, is_primes, leading_primes, operator_class,
		prime_count, single_char,
	},
	tree::{Node, NodeId, NodeKind, Slot},
	words::{is_abbreviation, is_function_word, is_text},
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
		/// The letter is an item of an enclosed list, or part of one.
		list_item: bool,
	},
	/// A function name such as `sin` (Rule 18).
	Function,
	/// A sign that stands for a thing, as the empty set does (Rule 23.7).
	Symbol,
	/// An angle sign or a shape (Rule 17). `after_operand` is true if
	/// something that ends an operand comes straight before it.
	Shape {
		after_operand: bool,
	},
	/// One word or abbreviation (Rules 4.6.8 and 10). `letter` is true for
	/// an abbreviation of one letter, which takes the English-letter
	/// indicator (Rule 10.3).
	Word {
		letter: bool,
	},
	/// Not a sign: the place before a word, where its space goes if what
	/// comes before it calls for one (Rules 10.6 and 20.1).
	BeforeWord {
		abbreviation: bool,
	},
	/// Not a sign: the place after a word and its scripts, likewise. The
	/// token's level is the level of the word.
	AfterWord {
		abbreviation: bool,
		/// The word is a function name that is not abbreviated, such as
		/// `sine`, and what comes next is its argument.
		function: bool,
	},
	/// Not a sign: the place after a function name or a shape and its
	/// scripts, where its space goes if anything follows that calls for one
	/// (Rules 17.10.1 and 18.4.1).
	/// The token's level is the level of the function name.
	FunctionSpace,
	/// A comma between items. On the baseline it is dot 6 and a space; in a
	/// superscript or subscript it is the contracted comma (Rule 14.7).
	/// `list` is true for a comma that separates the items of an enclosed
	/// list (Rule 3.5).
	Comma {
		list: bool,
	},
	/// `:`, `;`, `.`, or `?` (Rule 8).
	Punctuation,
	/// An opening quotation mark.
	OpenQuote,
	/// A closing one.
	CloseQuote,
	/// The short dash (Rule 8.7).
	Dash,
	/// An indicator that ends a part of a fraction or of a radical: the
	/// fraction line, the closing fraction indicator, the radical sign after
	/// an index, and the termination indicator.
	CloseIndicator,
	/// The factorial sign (Rule 23.9), or the percent sign (Rule 23.15).
	Factorial,
	/// Primes (Rule 23.16), unspaced from what they mark.
	Prime,
	/// The ellipsis (Rule 8.8). Spaces around it are added when it is
	/// written. `in_function_script` is true if it is in the scripts of a
	/// function name, where a space after it reads as the name's own.
	Ellipsis {
		in_function_script: bool,
	},
	/// `+ − ± ∓`
	Sign,
	/// `× ⋅ ÷ / ∪ ∩ ∖ ∧ ∨ |`
	Operation,
	/// `∀ ∃`, and the `!` of `∃!` (Rule 23.17).
	Quantifier,
	/// A tilde that means "not" (Rule 20.9).
	Not,
	Comparison,
	OpenGroup,
	CloseGroup,
	/// A fraction or radical indicator.
	Indicator,
	/// The multipurpose indicator that begins an expression with something
	/// over or under it (Rule 15.2.1). `comparison` is true if the whole is
	/// a sign of comparison (Rule 21.8).
	Modifies {
		comparison: bool,
	},
	/// The termination indicator of a modified sign of comparison.
	EndComparison,
	/// The bar over or under a single digit or letter (Rules 15.2.2 and
	/// 15.2.3).
	Bar,
	/// Braille the parser did not understand, written back as it was.
	Raw,
	/// Not a sign: a script begins here, at this token's level.
	Enter(Slot),
	/// Not a sign: the level must be stated here even if it is already in
	/// effect (Rule 14.11.2).
	Restate,
}

impl Kind {
	/// True for a token that is not a sign, but a place where something may
	/// have to be written.
	fn is_place(self) -> bool {
		matches!(
			self,
			Kind::Enter(_) | Kind::Restate | Kind::FunctionSpace | Kind::BeforeWord { .. } | Kind::AfterWord { .. }
		)
	}

	/// True for what begins a sign of comparison.
	fn compares(self) -> bool {
		matches!(self, Kind::Comparison | Kind::Modifies { comparison: true })
	}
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
		NodeKind::Scripts { base, .. } | NodeKind::Modified { base, .. } => contained_order(base, budget),
		_ => None,
	}
}

/// The cells of a numeral: digits, a decimal point (Rule 3.2), and commas
/// that group the digits (Rule 8.6.2).
fn numeral_cells(text: &str) -> Vec<Cell> {
	text.bytes()
		.map(|b| match b {
			b'.' => nem::DOTS46,
			b',' => nem::DOT6,
			digit => nem::digit_cell(digit),
		})
		.collect()
}

/// True if the last thing written for `node` is a level indicator.
fn ends_in_empty_script(node: &Node, budget: usize) -> bool {
	let Some(budget) = budget.checked_sub(1) else { return false };
	let goes_on = match &node.kind {
		NodeKind::Row(_) | NodeKind::Group { close: None, .. } => true,
		NodeKind::Fraction { closed, .. } | NodeKind::Radical { closed, .. } => !closed,
		// Primes are written before a subscript.
		NodeKind::Scripts { sub, sup, .. }
			if [sup.as_ref().filter(|sup| !is_primes(sup)), sub.as_ref()]
				.into_iter()
				.flatten()
				.next()
				.is_some_and(|script| script.is_empty_row()) =>
		{
			return true;
		}
		NodeKind::Scripts { .. } | NodeKind::Modified { open: Some(_), .. } => true,
		_ => false,
	};
	// Past an empty radicand, to the index before it.
	let last = node.children().into_iter().rev().map(|(_, child)| child).find(|child| !child.is_empty_row());
	goes_on && last.is_some_and(|last| ends_in_empty_script(last, budget))
}

fn is_comma(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Operator(op) if op == sym::COMMA)
}

/// True if a sign of comparison, or a mark of punctuation other than the
/// comma, is written anywhere inside `node`.
fn rules_out_list(node: &Node, budget: usize) -> bool {
	let Some(budget) = budget.checked_sub(1) else { return false };
	match &node.kind {
		NodeKind::Operator(op) => operator_class(op) == OperatorClass::Comparison || sym::is_punctuation(op),
		// A question mark that stands for an operand is not punctuation.
		NodeKind::Row(items) => items.iter().enumerate().any(|(i, item)| {
			let omission = matches!(&item.kind, NodeKind::Operator(op) if op == sym::QUESTION);
			!(omission && !ends_operand(&items[..i])) && rules_out_list(item, budget)
		}),
		_ => node.children().into_iter().any(|(_, child)| rules_out_list(child, budget)),
	}
}

fn holds_text(node: &Node, budget: usize) -> bool {
	let Some(budget) = budget.checked_sub(1) else { return false };
	is_text(node) || node.children().into_iter().any(|(_, child)| holds_text(child, budget))
}

/// Rule 3.5.1: an enclosed list is a sequence of items inside grouping
/// signs, separated by commas, with no sign of comparison in it, no other
/// mark of punctuation, and no word or abbreviation. Rule 3.5.4 lets set
/// notation, which is in braces, have words. `body` is what the grouping
/// signs enclose, and `open` is the first of them.
///
/// A group that has not been closed yet is judged by what it holds so far,
/// so that the braille does not change when its closing sign arrives.
fn is_enclosed_list(open: &str, body: &Node, budget: usize) -> bool {
	body.row_items().is_some_and(|items| items.iter().any(is_comma))
		&& !rules_out_list(body, budget)
		&& (open == "{" || !holds_text(body, budget))
}

struct Linearizer {
	tokens: Vec<Token>,
	levels: Levels,
	problems: Vec<(DiagnosticCode, NodeId, String)>,
	/// Readings the braille will not keep apart.
	ambiguities: Vec<Diagnostic>,
	/// The vertical bars with no partner yet, and how many tokens there were
	/// after what they hold.
	unclosed_bars: Vec<(NodeId, usize)>,
	/// The bars that mean "such that" and would be read as left ones if
	/// nothing came after them, and how many tokens there were then.
	late_bars: Vec<(NodeId, usize)>,
	/// The bars that mean "such that" while a single bar before them is still
	/// open, and how many tokens there were then. Only a space after them
	/// shows that they are not its partner.
	inner_bars: Vec<(NodeId, usize)>,
	/// The unspaced single bars after an ellipsis, whose space comes before
	/// them, and how many tokens there were then. With a space after it too,
	/// such a bar would be read as "such that".
	spaced_bars: Vec<(NodeId, usize)>,
	close_unclosed: bool,
	max_height: usize,
	/// The next row to be flattened is the body of an enclosed list.
	list_row: bool,
	/// The item being flattened stands directly in an enclosed list.
	in_list: bool,
	/// A function name has been written whose space is still to be placed:
	/// its level and node.
	owed_space: Option<(LevelId, NodeId)>,
	/// The same for a word: its level and node, and the token that marks the
	/// place.
	owed_word: Option<(LevelId, NodeId, Kind)>,
	/// What is being flattened is in the scripts of a function name, with
	/// only other scripts in between.
	in_function_script: bool,
	/// Where the node flattened next stands, as far as vertical bars care.
	place: Place,
	/// The numeral flattened next has digits after it that have something
	/// over or under them, so that it may be no more than a decimal point.
	digits_follow: bool,
	/// The item before the one flattened next has scripts.
	after_scripts: bool,
	/// The sign flattened next has something over or under it that is not a
	/// mark, such as a bar.
	limited: bool,
	/// Something has been written that is best checked by reading it.
	doubtful: bool,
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

	/// Rule 7.2.1: a letter in a typeface has its typeform indicator and
	/// then, always, its alphabetic indicator. A German letter (Rule 6.2)
	/// has only the German-letter indicator.
	fn styled_letter(&mut self, node: &Node, face: Face, plain: char, level: LevelId) {
		let Some(spelling) = letters::letter_spelling(plain) else {
			let message =
				format!("{plain:?} in {} type is not a letter this crate writes; it was left out", face.name());
			return self.unsupported(node, message);
		};
		let typeform = nem::TYPEFORMS.iter().find(|(f, _)| *f == face).map_or("", |(_, braille)| braille);
		let mut cells = cells(typeform);
		match (face, spelling.greek) {
			(Face::Fraktur, _) => {}
			(_, true) => cells.push(nem::DOTS46),
			(_, false) => cells.push(nem::SUBSCRIPT),
		}
		if spelling.capital {
			cells.push(nem::DOT6);
		}
		cells.push(spelling.cell);
		if face == Face::Fraktur && cells == self::cells("_L") {
			let message = "a German l is the same braille as the identity sign";
			self.problems.push((DiagnosticCode::AmbiguousSymbol, node.id, message.to_string()));
		}
		// The indicators are always there, so nothing around it calls for
		// an English-letter indicator, as a plain letter's neighbours may.
		let kind = Kind::Letter { english: false, list_item: self.in_list };
		let label = match face {
			Face::Bold => "boldface letter",
			Face::DoubleStruck => "barred letter",
			Face::Script => "script letter",
			Face::SansSerif => "sans-serif letter",
			Face::Fraktur => "German letter",
		};
		self.push(kind, cells, level, node.id, Part::Atom, label);
	}

	/// A child slot, which should be a row.
	fn slot(&mut self, slot: &Node, level: LevelId, radicals: usize, height: usize) {
		match slot.row_items() {
			Some(items) => self.row(items, level, radicals, height + 1),
			None => {
				self.list_row = false;
				self.in_list = false;
				self.node(slot, None, level, radicals, height);
				self.settle_function_space();
			}
		}
	}

	fn row(&mut self, items: &[Node], level: LevelId, radicals: usize, height: usize) {
		let list = std::mem::take(&mut self.list_row);
		let mut place = std::mem::take(&mut self.place);
		for (i, item) in items.iter().enumerate() {
			self.place = place;
			place.pass_in_braille(item);
			let previous = i.checked_sub(1).map(|j| &items[j]);
			self.in_list = list;
			self.digits_follow = items.get(i + 1).is_some_and(is_modified_numeral);
			self.after_scripts = previous.is_some_and(|before| matches!(before.kind, NodeKind::Scripts { .. }));
			self.node(item, previous, level, radicals, height);
			self.settle_function_space();
		}
		self.in_list = false;
	}

	/// Rule 18.4.1: the space after a function name follows whatever the
	/// name carries. This is called when an item is finished, which is
	/// after the scripts of a function name that is their base.
	fn settle_function_space(&mut self) {
		if let Some((level, node)) = self.owed_space.take() {
			self.push(Kind::FunctionSpace, Vec::new(), level, node, Part::Extra, "");
		}
		if let Some((level, node, kind)) = self.owed_word.take() {
			self.push(kind, Vec::new(), level, node, Part::Extra, "");
		}
	}

	/// The words of a [`NodeKind::Text`]. Rule 4.6.8.b: no contractions are
	/// used in words that are part of the mathematics, and Rule 10.5 says
	/// the same of abbreviations.
	fn text(&mut self, node: &Node, text: &str, level: LevelId) {
		// Marks of punctuation go before all of it or after a word.
		const MARKS: [char; 4] = [',', ';', ':', '?'];
		let words = text.trim_start_matches(MARKS);
		let leading = &text[..text.len() - words.len()];
		for word in words.split_whitespace() {
			let body = word.trim_end_matches(MARKS);
			let other = body.chars().find(|c| !(c.is_ascii_alphabetic() || matches!(c, '.' | '-' | '\'')));
			if other.is_some() || !body.contains(|c: char| c.is_ascii_alphabetic()) {
				let what = other.map_or_else(|| format!("{word:?}"), |c| format!("{c:?}"));
				self.unsupported(node, format!("the text {text:?} has {what} in it, and was left out"));
				return;
			}
		}
		self.marks(node, leading, 0, level);
		let mut at = leading.len();
		let in_phrase = words.trim().contains(' ');
		for word in words.split(' ') {
			let body = word.trim_end_matches(MARKS);
			if !body.is_empty() {
				self.settle_function_space();
				self.word(node, body, at, level, in_phrase);
				self.marks(node, &word[body.len()..], at + body.len(), level);
			}
			at += word.len() + 1;
		}
	}

	/// Marks of punctuation that begin at `at` in a text.
	fn marks(&mut self, node: &Node, marks: &str, at: usize, level: LevelId) {
		for (i, mark) in marks.chars().enumerate() {
			self.settle_function_space();
			let part = Part::Char((at + i) as u32);
			if mark == ',' {
				let list = self.in_list;
				let cell = if level == BASELINE { nem::DOT6 } else { nem::CONTRACTED_COMMA };
				self.push(Kind::Comma { list }, vec![cell], level, node.id, part, "comma");
			} else if let Some(sign) = sign_for(PUNCTUATION, mark.encode_utf8(&mut [0; 4])) {
				self.sign(Kind::Punctuation, sign, level, node.id, part);
			}
		}
	}

	/// One word, which begins at `at` in the text it is in.
	fn word(&mut self, node: &Node, word: &str, at: usize, level: LevelId, in_phrase: bool) {
		let abbreviation = is_abbreviation(word);
		// A hyphen that begins it joins it to what it follows.
		if !word.starts_with('-') {
			self.push(Kind::BeforeWord { abbreviation }, Vec::new(), level, node.id, Part::Extra, "");
		}
		let letter =
			word.trim_end_matches('.').len() == 1 && !(word == "a" || (in_phrase && matches!(word, "A" | "I")));
		// Rule 5.3.2: in an abbreviation two capitalization indicators apply
		// to all the letters after them, up to a sign that is not a letter.
		let mut cells = Vec::with_capacity(word.len() + 2);
		let mut rest = word;
		while let Some(c) = rest.chars().next() {
			let run = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
			let (letters, after) = rest.split_at(run);
			if run == 0 {
				cells.push(match c {
					'-' => Cell::ascii(b'-'),
					'.' => nem::LITERARY_PERIOD,
					_ => nem::DOT3,
				});
				rest = &rest[1..];
				continue;
			}
			let all_capital = letters.len() > 1 && letters.bytes().all(|b| b.is_ascii_uppercase());
			if all_capital {
				cells.extend([nem::DOT6, nem::DOT6]);
			}
			for b in letters.bytes() {
				if b.is_ascii_uppercase() && !all_capital {
					cells.push(nem::DOT6);
				}
				cells.push(Cell::ascii(b.to_ascii_uppercase()));
			}
			rest = after;
		}
		self.push(Kind::Word { letter }, cells, level, node.id, Part::Char(at as u32), "text");
		let function = is_function_word(word);
		self.owed_word = Some((level, node.id, Kind::AfterWord { abbreviation, function }));
	}

	/// `previous` is the item before `node` in its row, `radicals` the number
	/// of radicals `node` is inside, and `height` how deep in the tree it is.
	fn node(&mut self, node: &Node, previous: Option<&Node>, level: LevelId, radicals: usize, height: usize) {
		// What a group, fraction, or radical holds is no longer directly in
		// the scripts of a function name.
		let in_function_script = self.in_function_script;
		// But a bar after an operand could be a single one, which holds
		// nothing.
		let encloses = match &node.kind {
			NodeKind::Group { open, .. } => open != sym::BAR || !self.place.after_operand,
			kind => matches!(kind, NodeKind::Fraction { .. } | NodeKind::Radical { .. } | NodeKind::Modified { .. }),
		};
		if encloses {
			self.in_function_script = false;
		}
		self.flatten(node, previous, level, radicals, height);
		self.in_function_script = in_function_script;
	}

	fn flatten(&mut self, node: &Node, previous: Option<&Node>, level: LevelId, radicals: usize, height: usize) {
		if height > self.max_height {
			self.problems.push((
				DiagnosticCode::NestingTooDeep,
				node.id,
				"this part of the tree is nested too deeply and was left out".to_string(),
			));
			return;
		}
		let place = std::mem::take(&mut self.place);
		let digits_follow = std::mem::take(&mut self.digits_follow);
		let after_scripts = std::mem::take(&mut self.after_scripts);
		match &node.kind {
			NodeKind::Row(items) => {
				self.place = place;
				self.row(items, level, radicals, height + 1);
			}
			NodeKind::Number(text) => {
				if is_grouped_number(text) || (digits_follow && sym::is_numeral_start(text)) {
					self.push(Kind::Number, numeral_cells(text), level, node.id, Part::Char(0), "digit");
				} else {
					self.unsupported(node, format!("the numeral {text:?} is not plain digits and was left out"));
				}
			}
			NodeKind::Identifier(text) if is_function_name(text) => {
				// Rule 18.1: a function name is written as its letters.
				let cells = text.bytes().map(|b| Cell::ascii(b.to_ascii_uppercase())).collect();
				self.push(Kind::Function, cells, level, node.id, Part::Atom, "function name");
				self.owed_space = Some((level, node.id));
			}
			NodeKind::Text(text) => self.text(node, text, level),
			NodeKind::Identifier(text) if text == sym::EMPTY_SET => {
				self.sign(Kind::Symbol, &nem::EMPTY_SET, level, node.id, Part::Atom);
				if place.after_operand && !place.after_function {
					self.ambiguities.push(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							node.id,
							"directly after something, the empty set is the same braille as a closing quotation mark",
						)
						.with_alternatives(&["the empty set"]),
					);
				}
			}
			NodeKind::Identifier(text) if text == sym::INFINITY => {
				self.sign(Kind::Symbol, &nem::INFINITY, level, node.id, Part::Atom);
			}
			NodeKind::Identifier(text) if let Some(sign) = nem::CURRENCY.iter().find(|sign| sign.print == text) => {
				self.sign(Kind::Symbol, sign, level, node.id, Part::Atom);
			}
			NodeKind::Identifier(text) if text == sym::PARTIAL => {
				self.sign(Kind::Symbol, &nem::PARTIAL, level, node.id, Part::Atom);
			}
			NodeKind::Identifier(text) if text == sym::NABLA => {
				self.sign(Kind::Symbol, &nem::NABLA, level, node.id, Part::Atom);
			}
			NodeKind::Identifier(text) if sym::is_shape(text) => {
				// What comes after it decides whether it is read as one.
				self.doubtful = true;
				if let Some(sign) = sign_for(nem::SHAPES, text) {
					let after_operand = place.after_operand && !place.after_function;
					self.sign(Kind::Shape { after_operand }, sign, level, node.id, Part::Atom);
					self.owed_space = Some((level, node.id));
				}
			}
			NodeKind::Identifier(text) if let Some((face, plain)) = single_char(text).and_then(faces::split) => {
				self.styled_letter(node, face, plain, level);
			}
			NodeKind::Identifier(text) => match single_char(text).and_then(letters::letter_spelling) {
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
					let kind = Kind::Letter { english: !spelling.greek, list_item: self.in_list };
					self.push(kind, cells, level, node.id, Part::Atom, label);
				}
				None => self.unsupported(
					node,
					format!("{text:?} is not a letter or a function name that is supported, and was left out"),
				),
			},
			NodeKind::Operator(op) if op == sym::BAR => {
				// Both halves of a double bar have the same id. How those are
				// read is found by reading them.
				let half = self.tokens.last().is_some_and(|before| before.node == node.id);
				self.sign(Kind::Operation, &nem::BAR, level, node.id, Part::Atom);
				// After a function name and its space a bar is a left one.
				if !half && (!place.fits_single_bar() || place.after_function) {
					self.bar_misread(node.id);
				} else if place.after_ellipsis {
					self.spaced_bars.push((node.id, self.tokens.len()));
				}
			}
			NodeKind::Operator(op) if op == sym::SUCH_THAT => {
				// Rule 21.7.
				self.sign(Kind::Comparison, &nem::SUCH_THAT, level, node.id, Part::Atom);
				match place.such_that_in_open_bar() {
					_ if !place.after_operand => self.bar_misread(node.id),
					Some(false) => self.bar_misread(node.id),
					Some(true) => self.inner_bars.push((node.id, self.tokens.len())),
					None if place.after_function || place.after_ellipsis => {
						self.late_bars.push((node.id, self.tokens.len()));
					}
					None => {}
				}
			}
			NodeKind::Operator(op) => self.operator(node, op, level, place),
			NodeKind::Group { open, body, close } => {
				let bars = [Some(open), close.as_ref()].into_iter().flatten().any(|d| d == sym::BAR);
				match delimiter_for(open) {
					Some(sign) => self.sign(Kind::OpenGroup, sign, level, node.id, Part::Open),
					None => self.unsupported(node, format!("the delimiter {open:?} is not supported and was left out")),
				}
				self.list_row = is_enclosed_list(open, body, self.max_height);
				self.place = Place::inside(open);
				self.slot(body, level, radicals, height + 1);
				self.list_row = false;
				if let Some(close) = close {
					match delimiter_for(close) {
						Some(sign) => self.sign(Kind::CloseGroup, sign, level, node.id, Part::Close),
						None => {
							self.unsupported(node, format!("the delimiter {close:?} is not supported and was left out"))
						}
					}
				}
				if bars {
					self.check_bars(node, body, close.is_some(), place, level);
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
					let part = Part::Before(Slot::Denominator);
					self.push(Kind::CloseIndicator, line, level, node.id, part, "fraction line");
				}
				if let Some(denominator) = denominator {
					self.slot(denominator, level, radicals, height + 1);
				}
				if *closed || self.close_unclosed {
					self.push(
						Kind::CloseIndicator,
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
						// Rule 16.2. The directly-over indicator is the same.
						self.doubtful |= *closed;
						let open = with(nem::RADICAL_INDEX);
						self.push(Kind::Indicator, open, level, node.id, Part::Open, "index-of-radical indicator");
						self.slot(index, level, radicals + 1, height + 1);
						// The radical sign would have to go back to the level
						// of the radical first. After a level indicator with
						// nothing after it, that would be read as one more
						// level, so while the index is being typed the sign
						// is left for later.
						let waits = !(*closed || self.close_unclosed)
							&& radicand.is_empty_row()
							&& ends_in_empty_script(index, self.max_height);
						if !waits {
							let part = Part::Before(Slot::Radicand);
							self.push(Kind::CloseIndicator, vec![nem::RADICAL], level, node.id, part, "radical sign");
						}
					}
					None => self.push(Kind::Indicator, with(nem::RADICAL), level, node.id, Part::Open, "radical sign"),
				}
				self.slot(radicand, level, radicals + 1, height + 1);
				if *closed || self.close_unclosed {
					// Rule 16.1.1.
					self.push(
						Kind::CloseIndicator,
						with(nem::TERMINATION),
						level,
						node.id,
						Part::Close,
						"termination indicator",
					);
				}
			}
			NodeKind::Scripts { base, sub, sup, .. } => {
				self.after_scripts = after_scripts;
				self.scripts(node, base, sub.as_deref(), sup.as_deref(), level, radicals, height, place)
			}
			NodeKind::Modified { open, .. } => self.modified(node, *open, level, radicals, height, place),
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

	/// Reports a pair of bars that will not be read as one. The left and
	/// the right bar are the same cell, and `bars` says how they are read.
	fn check_bars(&mut self, node: &Node, body: &Node, closed: bool, place: Place, level: LevelId) {
		// A space follows a function name, and between two pairs of bars is
		// the multipurpose indicator (Rule 24.1.i): either shows that a left
		// bar comes next.
		let marked = place.after_function || (place.after_bars() && level == BASELINE);
		let opens = !(place.in_bars && place.after_operand) || marked;
		if !closed {
			self.unclosed_bars.push((node.id, self.tokens.len()));
		}
		// A bar after an operand is a single one if no partner comes.
		let single = !closed && place.after_operand && !place.after_function;
		let closes = !closed || (is_bar_group(node) && body.row_items().is_some_and(ends_operand));
		// After `∃` the bar would be the one that means "exactly one".
		if single || !(opens && closes) || place.after_exists {
			self.bars_misread(node.id);
		}
	}

	/// Reports a single bar that will be read as a left or a right one.
	fn bar_misread(&mut self, node: NodeId) {
		self.ambiguities.push(
			Diagnostic::for_node(
				DiagnosticCode::AmbiguousSymbol,
				node,
				"this single vertical bar is the same braille as one of a pair, which is how it will be read",
			)
			.with_alternatives(&["the single bar that was meant"]),
		);
	}

	fn bars_misread(&mut self, node: NodeId) {
		self.ambiguities.push(
			Diagnostic::for_node(
				DiagnosticCode::AmbiguousSymbol,
				node,
				"left and right vertical bars are the same braille, and these will be read as paired differently",
			)
			.with_alternatives(&["the pair of bars that was meant"]),
		);
	}

	fn operator(&mut self, node: &Node, op: &str, level: LevelId, place: Place) {
		if let Some(sign) = sign_for(nem::INTEGRALS, op) {
			self.doubtful = true;
			self.sign(Kind::Symbol, sign, level, node.id, Part::Atom);
		} else if let Some((_, small)) = sym::LARGE.iter().find(|(large, _)| *large == op) {
			self.large(node, small, level);
		} else if prime_count(op) > 0 {
			// A prime that does not begin a superscript keeps its place.
			let cells = vec![nem::DOT3; prime_count(op)];
			self.push(Kind::Prime, cells, level, node.id, Part::Atom, "prime");
		} else if op == sym::FACTORIAL && place.after_exists {
			self.sign(Kind::Quantifier, &nem::EXACTLY_ONE, level, node.id, Part::Atom);
		} else if op == sym::FACTORIAL {
			self.push(Kind::Factorial, vec![nem::FACTORIAL], level, node.id, Part::Atom, "factorial sign");
		} else if op == sym::PERCENT {
			self.sign(Kind::Factorial, &nem::PERCENT, level, node.id, Part::Atom);
		} else if op == sym::ELLIPSIS || op == sym::MIDLINE_ELLIPSIS {
			// Rule 8.8: three dot 3s "regardless of the number of dots
			// printed", and wherever they are printed.
			let kind = Kind::Ellipsis { in_function_script: self.in_function_script };
			self.push(kind, vec![nem::DOT3; 3], level, node.id, Part::Atom, "ellipsis");
		} else if op == sym::BLANK {
			// Rule 11.1.2. It is spaced as an ellipsis is.
			let kind = Kind::Ellipsis { in_function_script: self.in_function_script };
			self.sign(kind, &nem::LONG_DASH, level, node.id, Part::Atom);
		} else if op == sym::COMMA {
			let kind = Kind::Comma { list: self.in_list };
			if level == BASELINE {
				// Rule 8.6.
				self.push(kind, vec![nem::DOT6], level, node.id, Part::Atom, "comma");
			} else {
				// Rule 14.7.
				self.push(kind, vec![nem::CONTRACTED_COMMA], level, node.id, Part::Atom, "contracted comma");
			}
		} else if op == sym::QUESTION
			&& !place.after_operand
			&& self.tokens.last().is_none_or(|before| before.kind != Kind::OpenQuote)
		{
			// Rule 11.1.1: where an operand would be, it stands for one.
			self.doubtful = true;
			self.sign(Kind::Symbol, &nem::OMISSION, level, node.id, Part::Atom);
		} else if let Some(sign) = sign_for(PUNCTUATION, op) {
			self.sign(Kind::Punctuation, sign, level, node.id, Part::Atom);
		} else if sym::is_quote(op) || sym::is_dash(op) {
			self.quote_or_dash(node, op, level);
		} else if let Some(sign) = sign_for(OPERATION_SIGNS, op) {
			let kind = if operator_class(op) == OperatorClass::Sign { Kind::Sign } else { Kind::Operation };
			self.sign(kind, sign, level, node.id, Part::Atom);
		} else if let Some(sign) = sign_for(PREFIX_SIGNS, op).filter(|_| op != sym::TILDE || !place.after_operand) {
			// A tilde relates what is before it to what is after it (Rule
			// 21.6), and with nothing before it, it means "not" (20.9).
			let kind = if op == sym::TILDE { Kind::Not } else { Kind::Quantifier };
			self.sign(kind, sign, level, node.id, Part::Atom);
		} else if let Some(sign) = sign_for(COMPARISON_SIGNS, sym::ordinary_length(op)) {
			self.sign(Kind::Comparison, sign, level, node.id, Part::Atom);
			if matches!(op, sym::RATIO | sym::PROPORTION) && !place.after_operand {
				self.ambiguities.push(
					Diagnostic::for_node(
						DiagnosticCode::AmbiguousSymbol,
						node.id,
						"with nothing before it, this sign is the same braille as an indicator and a numeral",
					)
					.with_alternatives(&["the sign that was meant"]),
				);
			}
		} else if let Some(sign) = sign_for(GROUPING_SIGNS, op) {
			// A delimiter that is not paired into a group (Rule 19.1.2 keeps
			// unbalanced grouping signs as they are).
			let kind = if operator_class(op) == OperatorClass::Open { Kind::OpenGroup } else { Kind::CloseGroup };
			self.sign(kind, sign, level, node.id, Part::Atom);
		} else if op == sym::NOT {
			let message = "the Nemeth Code has no symbol for \"¬\", and it was left out; the sign the code has for \
			               \"not\" is the tilde, \"∼\" (Rule 20.9)";
			self.unsupported(node, message.to_string());
		} else if operator_class(op) != OperatorClass::Invisible {
			self.unsupported(node, format!("the sign {op:?} is not supported and was left out"));
		}
	}

	/// The code has one sign for `“`, for `«`, and for a straight quotation
	/// mark that stands where they do, and one for dashes of any length that
	/// are not omissions.
	fn quote_or_dash(&mut self, node: &Node, op: &str, level: LevelId) {
		self.doubtful = true;
		let (kind, sign) = match op {
			sym::OPEN_SINGLE_QUOTE => (Kind::OpenQuote, &nem::OPEN_QUOTES[1]),
			sym::CLOSE_SINGLE_QUOTE => (Kind::CloseQuote, &nem::CLOSE_QUOTES[1]),
			sym::DASH | sym::EM_DASH => (Kind::Dash, &nem::DASH),
			_ if operator_class(op) == OperatorClass::OpenQuote => (Kind::OpenQuote, &nem::OPEN_QUOTES[0]),
			_ => (Kind::CloseQuote, &nem::CLOSE_QUOTES[0]),
		};
		self.sign(kind, sign, level, node.id, Part::Atom);
	}

	/// A large operator, which is written as the letter or the sign of
	/// ordinary size that it looks like (Rule 20.4 and Example 15-37).
	/// Limits over and under it show which it is.
	fn large(&mut self, node: &Node, small: &str, level: LevelId) {
		self.doubtful = true;
		if !std::mem::take(&mut self.limited) {
			let message = format!("with nothing over or under it, \"{small}\" is the same braille as this sign");
			self.problems.push((DiagnosticCode::AmbiguousSymbol, node.id, message));
		}
		if let Some(spelling) = single_char(small).and_then(letters::letter_spelling) {
			let cells = vec![nem::DOTS46, nem::DOT6, spelling.cell];
			let kind = Kind::Letter { english: false, list_item: self.in_list };
			self.push(kind, cells, level, node.id, Part::Atom, "Greek letter");
		} else if let Some(sign) = sign_for(OPERATION_SIGNS, small) {
			self.sign(Kind::Operation, sign, level, node.id, Part::Atom);
		}
	}

	/// Rule 15.2.1: an expression with something over or under it has five
	/// parts: the multipurpose indicator, the expression, the directly-over
	/// or directly-under indicator, the modifier, and the termination
	/// indicator.
	fn modified(
		&mut self,
		node: &Node,
		open: Option<Slot>,
		level: LevelId,
		radicals: usize,
		height: usize,
		place: Place,
	) {
		self.doubtful = true;
		let (base, mut unders, mut overs) = layers(node);
		let height = height + unders.len().max(overs.len());
		let mut sign = None;
		// Rules 18.3 and 23.12: a bar over or under `lim` or an integral sign
		// is part of the sign.
		let takes_bar = match &base.kind {
			NodeKind::Identifier(name) => name == sym::LIMIT,
			NodeKind::Operator(op) => sym::is_integral(op),
			_ => false,
		};
		let one_bar = |rows: &[&Node]| rows.first().is_some_and(|row| bars(row) == Some(1));
		if takes_bar && open.is_none_or(|slot| slot != Slot::Base) {
			if one_bar(&unders) {
				sign = Some((nem::UNDER, unders.remove(0)));
			} else if one_bar(&overs) {
				sign = Some((nem::OVER, overs.remove(0)));
			}
		}
		let contracts = match &base.kind {
			NodeKind::Identifier(text) => single_char(text).and_then(letters::letter_spelling).is_some(),
			NodeKind::Number(text) => text.len() == 1 && is_grouped_number(text),
			_ => false,
		};
		let only = match (unders.as_slice(), overs.as_slice()) {
			([row], []) => Some((true, *row)),
			([], [row]) => Some((false, *row)),
			_ => None,
		};
		if let Some((under, row)) = only
			&& contracts
			&& bars(row) == Some(1)
			&& open.is_none()
		{
			// Rules 15.2.2 and 15.2.3.
			self.node(base, None, level, radicals, height + 1);
			if under {
				let part = Part::Before(Slot::Under);
				self.push(Kind::Bar, vec![nem::UNDER], level, node.id, part, "directly-under indicator");
			}
			let bar = row.row_items().and_then(<[Node]>::first).map_or(node.id, |bar| bar.id);
			self.push(Kind::Bar, vec![nem::HORIZONTAL_BAR], level, bar, Part::Atom, "horizontal bar");
			return;
		}
		if open == Some(Slot::Base) {
			self.problems.push((
				DiagnosticCode::NotRepresentable,
				node.id,
				"what this is over or under is not finished, which braille has no way to show".to_string(),
			));
		}
		if unders.iter().chain(&overs).any(|row| compounds(base, row)) {
			let message = "a bar, an arrow, or a tilde over or under this sign makes one sign of comparison with it \
			               (Nemeth Rule 21.9), which is not supported; it was written as a modifier";
			self.problems.push((DiagnosticCode::UnsupportedConstruct, node.id, message.to_string()));
		}
		let comparison = core_sign(base).is_some_and(|op| operator_class(op) == OperatorClass::Comparison);
		let steps = !unders.is_empty() || !overs.is_empty();
		if steps {
			let label = "multipurpose indicator";
			self.push(Kind::Modifies { comparison }, vec![nem::DOT5], level, node.id, Part::Open, label);
		}
		if let Some((cell, row)) = sign {
			let bar = row.row_items().and_then(<[Node]>::first).map_or(node.id, |bar| bar.id);
			let label = if cell == nem::UNDER { "bar under the sign" } else { "bar over the sign" };
			self.push(Kind::Indicator, vec![cell], level, bar, Part::Atom, label);
		} else if !steps {
			self.place = place;
		}
		self.limited = unders.iter().chain(&overs).any(|row| !is_accent(row));
		match &base.kind {
			NodeKind::Row(items) => self.row(items, level, radicals, height + 1),
			// Rule 22.1: an arrow that is modified is not contracted.
			NodeKind::Operator(op) if sym::ordinary_length(op) == sym::RIGHT_ARROW => {
				self.sign(Kind::Comparison, &nem::UNCONTRACTED_RIGHT_ARROW, level, base.id, Part::Atom);
			}
			_ => self.node(base, None, level, radicals, height),
		}
		self.limited = false;
		let owed_space = self.owed_space.take();
		self.settle_function_space();
		for (rows, cell, slot, label) in [
			(unders, nem::UNDER, Slot::Under, "directly-under indicator"),
			(overs, nem::OVER, Slot::Over, "directly-over indicator"),
		] {
			for (order, row) in rows.into_iter().enumerate() {
				let cells = vec![cell; order + 1];
				self.push(Kind::CloseIndicator, cells, level, node.id, Part::Before(slot), label);
				self.modifier(row, level, radicals, height);
			}
		}
		if steps && (!matches!(open, Some(Slot::Under | Slot::Over)) || self.close_unclosed) {
			let kind = if comparison { Kind::EndComparison } else { Kind::CloseIndicator };
			self.push(kind, vec![nem::TERMINATION], level, node.id, Part::Close, "termination indicator");
		}
		self.owed_space = owed_space;
	}

	/// What is over or under something.
	fn modifier(&mut self, row: &Node, level: LevelId, radicals: usize, height: usize) {
		if bars(row).is_some() {
			for bar in row.row_items().unwrap_or_default() {
				self.push(Kind::Symbol, vec![nem::HORIZONTAL_BAR], level, bar.id, Part::Atom, "horizontal bar");
			}
		} else if let (Some(sign), Some([mark])) =
			(only_sign(row).and_then(|op| sign_for(nem::MODIFIERS, op)), row.row_items())
		{
			self.sign(Kind::Symbol, sign, level, mark.id, Part::Atom);
		} else {
			self.slot(row, level, radicals, height + 1);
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
		place: Place,
	) {
		self.place = place;
		match &base.kind {
			NodeKind::Row(items) => self.row(items, level, radicals, height + 2),
			_ => self.node(base, None, level, radicals, height + 1),
		}
		// If the base is a function name, its space comes after these
		// scripts (Rule 18.4.1), not inside them.
		let owed_space = self.owed_space.take();
		let owed_word = self.owed_word.take();
		let in_function_script = self.in_function_script;
		self.in_function_script |= owed_space.is_some();
		let left = base.is_empty_row();
		let after_scripts = std::mem::take(&mut self.after_scripts);
		// What has scripts on both sides of it can be read in more ways than
		// one.
		self.doubtful |= left || matches!(base.kind, NodeKind::Scripts { .. });
		if matches!(base.kind, NodeKind::Scripts { .. }) || (left && after_scripts) {
			// Rule 14.11.2: scripts that are not simultaneous keep their
			// printed order, with the level of the base stated in between. Rule
			// 14.5.2: so do a right script and a left script after it.
			self.push(Kind::Restate, Vec::new(), level, node.id, Part::Extra, "");
		}

		// Rule 14.12.1: a prime never takes the superscript indicator.
		// Rule 14.12.2: primes that begin the superscript come first, before
		// any subscript; the rest of the superscript keeps its place.
		let sup_items = sup.and_then(Node::row_items).unwrap_or(&[]);
		let primes = leading_primes(sup_items);
		// Primes are read as primes only after an operand, and after a
		// base that ends in primes they read as more of the same.
		let base_ends_in_primes = matches!(
			&base.kind,
			NodeKind::Scripts { sub: None, sup: Some(inner), .. }
				if inner.row_items().is_some_and(|items| leading_primes(items) == items.len())
		);
		let first_script = if primes > 0 { sup_items.first() } else { sub.or(sup) };
		if let Some(first) = first_script
			&& (base_ends_in_primes || (primes > 0 && matches!(&base.kind, NodeKind::Operator(op) if op != sym::BLANK)))
		{
			self.ambiguities.push(
				Diagnostic::for_node(
					DiagnosticCode::AmbiguousSymbol,
					first.id,
					"these scripts will be read as belonging to the base inside, not to the whole of it",
				)
				.with_alternatives(&["scripts on the whole of a base that ends in primes, or on a sign"]),
			);
		}
		for prime in &sup_items[..primes] {
			let count = match &prime.kind {
				NodeKind::Operator(op) => prime_count(op),
				_ => 0,
			};
			self.push(Kind::Prime, vec![nem::DOT3; count], level, prime.id, Part::Atom, "prime");
		}

		// Rule 14.6: a numeric subscript needs no indicator when it is a
		// right subscript of first order (so the base is on the baseline),
		// its base is a letter or an abbreviated function name, and it
		// consists of a numeral only. A letter in a typeface is a letter
		// (Example 14-38).
		let mut sub = sub;
		let base_is_letter = matches!(
			&base.kind,
			NodeKind::Identifier(t) if is_function_name(t) || single_char(t).and_then(letters::letter_spelling).is_some()
				|| single_char(t).and_then(faces::split).is_some()
		) || matches!(&base.kind, NodeKind::Operator(op) if op == sym::SUM || op == sym::PRODUCT);
		if level == BASELINE
			&& base_is_letter
			&& let Some([number @ Node { kind: NodeKind::Number(text), .. }]) = sub.and_then(|s| s.row_items())
			&& is_grouped_number(text)
		{
			self.push(
				Kind::NumericSubscript,
				numeral_cells(text),
				level,
				number.id,
				Part::Char(0),
				"numeric subscript",
			);
			sub = None;
		}

		// Rule 14.11.1: when both are present the subscript comes first.
		if let Some(sub) = sub {
			let inner = self.levels.child(level, Step::Sub);
			self.push(Kind::Enter(Slot::Subscript), Vec::new(), inner, node.id, Part::Before(Slot::Subscript), "");
			self.slot(sub, inner, radicals, height + 1);
		}
		if let Some(sup) = sup {
			let inner = self.levels.child(level, Step::Sup);
			let slot = Slot::Superscript;
			if primes == 0 {
				self.push(Kind::Enter(slot), Vec::new(), inner, node.id, Part::Before(slot), "");
				self.slot(sup, inner, radicals, height + 1);
			} else if primes < sup_items.len() {
				self.push(Kind::Enter(slot), Vec::new(), inner, node.id, Part::Before(slot), "");
				self.list_row = false;
				self.row(&sup_items[primes..], inner, radicals, height + 2);
			}
		}
		self.owed_space = owed_space;
		self.owed_word = owed_word;
		self.in_function_script = in_function_script;
	}
}

/// What the last thing written was, as far as the numeric indicator cares
/// (Rule 3.3.1).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
	/// Nothing has been written.
	Start,
	Space,
	/// The space after a comma between the items of an enclosed list. A
	/// numeral that begins the next item takes no numeric indicator (Rule
	/// 3.5.2).
	ListSpace,
	/// A minus sign that began the expression or followed a space or a mark
	/// of punctuation.
	LeadingMinus,
	/// A mark of punctuation.
	Punctuation,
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
	/// What is pending is a script in a script whose indicator was just
	/// written, and goes on from it.
	continues: bool,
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
		let cells = self.levels.indicator(level);
		self.level_cells(&cells, level, node, part, label);
	}

	fn level_cells(&mut self, cells: &[Cell], level: LevelId, node: NodeId, part: Part, label: &'static str) {
		if level == BASELINE {
			// The baseline indicator is itself a dot 5.
			self.after_point = false;
		} else {
			self.guard_point(node);
		}
		self.write(cells, node, part, label);
		self.level = level;
		self.last = Last::Other;
		self.adjacent = None;
	}

	/// Writes the indicator of a script that has begun.
	fn flush_pending(&mut self) {
		let Some((level, node, slot)) = self.pending.take() else { return };
		let continues = std::mem::take(&mut self.continues);
		if self.level == level {
			// Two scripts in a row at the same level, the second with
			// nothing on the line before it. Without a break they would
			// read as one script.
			let parent = self.levels.parent(level);
			self.level_indicator(parent, node, Part::Extra, level_label(parent));
		}
		let label = if slot == Slot::Subscript { "subscript indicator" } else { "superscript indicator" };
		let mut cells = self.levels.indicator(level);
		if continues {
			// A left script that begins a script (Examples 14-29, 14-31, and
			// 14-33): one indicator states both levels.
			cells.drain(..cells.len() - 1);
		}
		self.level_cells(&cells, level, node, Part::Before(slot), label);
	}

	fn kappa_misread(&mut self, kappa: NodeId) {
		self.w.diag_full(
			Diagnostic::for_node(
				DiagnosticCode::AmbiguousSymbol,
				kappa,
				"kappa here has a space on each side, and will be read as an equals sign, which is the same braille",
			)
			.with_alternatives(&["the Greek letter kappa"]),
		);
	}

	/// The space on one side of a word. Rule 14.8.3: it returns to the
	/// baseline, so what comes next in a superscript or subscript has its
	/// level stated again.
	fn word_space(&mut self, node: NodeId) {
		self.space(node);
		self.level = BASELINE;
	}

	fn space(&mut self, node: NodeId) {
		self.after_point = false;
		self.write(&[Cell::BLANK], node, Part::Extra, "space");
		self.last = Last::Space;
		self.adjacent = None;
	}
}

/// How a shape stands to what is around it, where the space after it, if
/// it has one, would go.
enum ShapeSpacing {
	/// What comes next is its identification, with a space between (Rule
	/// 17.10.1).
	Identified,
	/// It comes between two things, where something was left out. Example
	/// 17-52 has no space if that is a sign of operation, and Examples 17-53
	/// and 6-19 have one on each side if it is something else.
	Between,
	/// It ends an operand that has something else before it, as in Example
	/// 17-51, or nothing that its identification could be comes next.
	Unspaced { after_operand: bool },
}

/// The spacing of the shape that token `i`, its [`Kind::FunctionSpace`],
/// belongs to. `None` for a function name.
fn shape_spacing(tokens: &[Token], i: usize) -> Option<ShapeSpacing> {
	let shape = tokens[..i].iter().rev().find(|t| t.node == tokens[i].node)?;
	let Kind::Shape { after_operand } = shape.kind else { return None };
	let is = |print: &str| sign_for(nem::SHAPES, print).is_some_and(|sign| shape.cells == cells(sign.braille));
	// A letter or a numeral in a circle stands for nothing left out.
	let circled = nem::SHAPES.iter().any(|sign| sym::is_circled(sign.print) && shape.cells == cells(sign.braille));
	let after_operand = after_operand && !circled;
	let mut after = tokens[i + 1..].iter();
	let unspaced = Some(ShapeSpacing::Unspaced { after_operand: after_operand && !is(sym::ANGLE) });
	let next = after.find(|t| {
		!matches!(
			t.kind,
			Kind::Enter(_)
				| Kind::Restate
				| Kind::BeforeWord { .. }
				| Kind::AfterWord { .. }
				| Kind::Modifies { comparison: false }
		)
	});
	let Some(next) = next else { return unspaced };
	if next.level != tokens[i].level && !matches!(tokens[i + 1].kind, Kind::Enter(_)) {
		return unspaced;
	}
	let identifies = match next.kind {
		Kind::Letter { .. } | Kind::Number | Kind::Function | Kind::Word { .. } => true,
		Kind::Symbol => is(sym::ANGLE) || next.cells == cells(nem::OMISSION.braille),
		Kind::Shape { .. } => is(sym::ANGLE),
		_ => false,
	};
	if !identifies {
		return unspaced;
	}
	// The vertices of a triangle are capital letters.
	let vertices = is(sym::TRIANGLE)
		&& matches!(next.kind, Kind::Letter { english: true, .. })
		&& next.cells.first() == Some(&nem::DOT6);
	Some(if !after_operand || is(sym::ANGLE) || vertices || matches!(next.kind, Kind::Word { .. }) {
		ShapeSpacing::Identified
	} else {
		ShapeSpacing::Between
	})
}

/// True if a numeral straight after `shape` is kept from it with dot 5
/// (Rule 24.1.j): if it is a regular polygon, which is written with how many
/// sides it has.
fn is_polygon(shape: &Token) -> bool {
	matches!(shape.kind, Kind::Shape { .. }) && shape.cells.last().is_some_and(|&c| nem::cell_digit(c).is_some())
}

/// True if the space after a function name or a shape, at token `i`, is
/// written.
fn function_space_wanted(tokens: &[Token], i: usize) -> bool {
	match shape_spacing(tokens, i) {
		Some(ShapeSpacing::Identified) => return true,
		// In a script dot 5 would return to the baseline.
		Some(ShapeSpacing::Between) => {
			let number = next_sign(tokens, i).is_some_and(|next| next.kind == Kind::Number);
			return number && tokens[i].level != BASELINE;
		}
		Some(ShapeSpacing::Unspaced { .. }) => return false,
		None => {}
	}
	// What the name carries comes before its space, so this begins a left
	// script of what comes next.
	if tokens.get(i + 1).is_some_and(|next| matches!(next.kind, Kind::Enter(_))) {
		return true;
	}
	next_sign(tokens, i).is_some_and(|next| {
		next.level == tokens[i].level
			&& !next.kind.compares()
			&& !matches!(
				next.kind,
				Kind::Comma { .. }
					| Kind::Punctuation
					| Kind::CloseQuote
					| Kind::Dash
					| Kind::CloseGroup
					| Kind::CloseIndicator
			)
	})
}

/// True if the sign before token `i` is a word at the same level with
/// nothing attached to it, so that punctuation is literary (Rule 8.3.2).
fn follows_word(tokens: &[Token], i: usize) -> bool {
	let before = tokens[..i].iter().rev().find(|n| !matches!(n.kind, Kind::AfterWord { .. }));
	before.is_some_and(|n| matches!(n.kind, Kind::Word { .. }) && n.level == tokens[i].level)
}

/// Rule 8.2.16: a mark after a comma or a dash has the punctuation indicator
/// if it would have one with those taken out. This is true if it would not,
/// because only a word, or nothing, comes before them.
fn plain_before_dash(tokens: &[Token], i: usize) -> bool {
	// No print has more of them in a row than this.
	let passed =
		tokens[..i].iter().rev().take(16).take_while(|t| matches!(t.kind, Kind::Dash | Kind::Comma { .. })).count();
	let at = i - passed;
	passed > 0 && (follows_word(tokens, at) || tokens[..at].iter().all(|t| t.cells.is_empty()))
}

/// True if print has a space between `before` and an opening quotation mark
/// after it: if something that a quotation is not joined to comes before
/// it.
fn space_before_quote(before: &Token) -> bool {
	match before.kind {
		Kind::OpenGroup
		| Kind::Indicator
		| Kind::OpenQuote
		| Kind::Dash
		| Kind::Sign
		| Kind::Operation
		| Kind::Quantifier
		| Kind::Not
		| Kind::Comma { .. }
		| Kind::Modifies { .. } => false,
		Kind::CloseIndicator => before.part == Part::Close,
		_ => true,
	}
}

fn is_sign(token: &Token, print: &str) -> bool {
	sign_for(OPERATION_SIGNS, print).is_some_and(|sign| token.cells == cells(sign.braille))
}

/// Whether a word has a space between it and `before`. Rule 10.6.1 puts one
/// on either side of an abbreviation. Rule 10.6.2 excepts what applies to
/// it, a slash, and a fraction line, and Rule 20.1.2 a word next to a sign of
/// operation. A multiplication dot has no space after it: Rule 10.6.2 says
/// so where the abbreviation "has no related value", and one after a dot
/// never has.
fn space_before_word(before: &Token, abbreviation: bool) -> bool {
	match before.kind {
		Kind::Sign => abbreviation,
		Kind::Operation => {
			abbreviation
				&& !is_sign(before, sym::SLASH)
				&& !is_sign(before, sym::DOT)
				&& before.cells != cells(nem::BAR.braille)
		}
		Kind::OpenGroup
		| Kind::Indicator
		| Kind::Comma { .. }
		| Kind::Punctuation
		| Kind::OpenQuote
		| Kind::Dash
		| Kind::Quantifier
		| Kind::Not
		| Kind::Modifies { .. }
		| Kind::EndComparison
		| Kind::Comparison => false,
		Kind::CloseIndicator => before.part == Part::Close,
		_ => true,
	}
}

/// Whether the word and scripts that end before token `i` have a space
/// after them. A multiplication dot takes one before it only if a value
/// comes after it.
fn space_after_word(tokens: &[Token], i: usize, abbreviation: bool) -> bool {
	let Some(k) = (i + 1..tokens.len()).find(|&k| !tokens[k].kind.is_place()) else { return false };
	let next = &tokens[k];
	if next.level != tokens[i].level {
		return false;
	}
	match next.kind {
		Kind::Sign => abbreviation,
		Kind::Operation => {
			let units = is_sign(next, sym::DOT)
				&& next_sign(tokens, k).is_some_and(|after| matches!(after.kind, Kind::Word { .. } | Kind::OpenGroup));
			abbreviation && !is_sign(next, sym::SLASH) && !units && next.cells != cells(nem::BAR.braille)
		}
		Kind::Comma { .. }
		| Kind::Punctuation
		| Kind::CloseQuote
		| Kind::Dash
		| Kind::CloseGroup
		| Kind::CloseIndicator
		| Kind::EndComparison
		| Kind::Modifies { comparison: true }
		| Kind::Comparison
		| Kind::Ellipsis { .. }
		| Kind::Prime
		| Kind::Factorial => false,
		// One that a hyphen begins is joined to this one.
		Kind::Word { .. } => next.cells.first() != Some(&Cell::ascii(b'-')),
		_ => true,
	}
}

/// The next sign after token `i`, passing over the tokens that are not
/// signs themselves.
fn next_sign(tokens: &[Token], i: usize) -> Option<&Token> {
	tokens[i + 1..].iter().find(|n| !n.kind.is_place())
}

/// For the tokens before a space that a kappa does not expect, before an
/// ellipsis or after the scripts of a function name: the last of them, if it is a
/// kappa that will be read as an equals sign. After a function name or an
/// ellipsis either could come, and in a run of the two, the reader takes
/// the last to be the sign. With `in_function_script` the kappa ends a
/// script of a function name, where either could come after any space.
fn kappa_like_equals(before: &[Token], in_function_script: bool) -> Option<NodeId> {
	let same_cells = cells(sign_for(COMPARISON_SIGNS, sym::EQUALS)?.braille);
	let mut signs = before.iter().rev().filter(|t| !matches!(t.kind, Kind::Enter(_) | Kind::Restate));
	let last = signs.next().filter(|t| matches!(t.kind, Kind::Letter { .. }) && t.cells == same_cells)?;
	let mut signs = signs.peekable();
	if in_function_script && signs.peek().is_some_and(|t| t.kind == Kind::Comparison) {
		return Some(last.node);
	}
	let first = signs.find(|t| t.cells != same_cells)?;
	// After a bar that may be a left one it is as at the beginning.
	let after_bar = in_function_script && first.kind == Kind::Operation && first.cells == cells(nem::BAR.braille);
	(after_bar || matches!(first.kind, Kind::FunctionSpace | Kind::Ellipsis { .. })).then_some(last.node)
}

/// The tokens that write something, and the places for the space after a
/// function name.
fn signs_and_spaces(tokens: &[Token]) -> Vec<&Token> {
	tokens.iter().filter(|t| !t.cells.is_empty() || t.kind == Kind::FunctionSpace).collect()
}

/// The numerals `.1` that come between a single bar, which could be a left
/// one, and the space after the scripts of a function name. With a space
/// after them the same cells are a greater-than sign.
fn numerals_like_greater(tokens: &[Token]) -> Vec<NodeId> {
	let greater = cells(sign_for(COMPARISON_SIGNS, sym::GREATER).map_or("", |sign| sign.braille));
	let bar = cells(nem::BAR.braille);
	let written = signs_and_spaces(tokens);
	let misread = |four: &&[&Token]| {
		four[0].cells == bar
			&& four[1].kind == Kind::Number
			&& four[1].cells == greater
			&& four[2].kind == Kind::FunctionSpace
	};
	written.windows(4).filter(misread).map(|four| four[1].node).collect()
}

/// The tildes that mean "not", stand before a kappa, and have nothing but a
/// space, if anything, on either side of the two.
fn tildes_like_compounds(tokens: &[Token]) -> Vec<NodeId> {
	let equals = cells(sign_for(COMPARISON_SIGNS, sym::EQUALS).map_or("", |sign| sign.braille));
	let written = signs_and_spaces(tokens);
	let begins = |before: Option<&&Token>| {
		before.is_none_or(|t| {
			// A single bar may be a left one. Another tilde has a dot 5 after it.
			matches!(
				t.kind,
				Kind::Comparison
					| Kind::Not
					| Kind::Comma { .. }
					| Kind::Punctuation
					| Kind::OpenGroup
					| Kind::OpenQuote
					| Kind::Dash
			) || t.cells == cells(nem::BAR.braille)
		})
	};
	let ends = |after: Option<&&Token>| {
		after.is_none_or(|t| {
			matches!(
				t.kind,
				Kind::Comparison | Kind::CloseGroup | Kind::CloseQuote | Kind::Ellipsis { .. } | Kind::FunctionSpace
			)
		})
	};
	written
		.windows(2)
		.enumerate()
		.filter(|(i, pair)| {
			pair[0].kind == Kind::Not
				&& pair[1].cells == equals
				&& begins(i.checked_sub(1).and_then(|i| written.get(i)))
				&& ends(written.get(i + 2))
		})
		.map(|(_, pair)| pair[0].node)
		.collect()
}

/// True if a letter next to this token has a mark of punctuation or the
/// space of a word there.
fn stands_apart(token: &Token) -> bool {
	matches!(
		token.kind,
		Kind::Comma { .. }
			| Kind::Punctuation
			| Kind::OpenQuote
			| Kind::CloseQuote
			| Kind::Dash
			| Kind::BeforeWord { .. }
			| Kind::AfterWord { function: false, .. }
	) && token.level == BASELINE
}

/// Rule 6.3.1: a "single letter" takes the English-letter indicator: an
/// English letter in regular type with a space or a mark of punctuation on
/// each side. The spaces this crate writes are those around comparison
/// signs and words, after function names, and after commas. Rule 6.4.7 excludes a
/// letter next to a comparison sign and Rule 6.4.2 one that follows a
/// function name, which leaves a letter that stands alone between marks of
/// punctuation or words, or between one and the beginning or the end of the
/// expression. A whole word that is a function name counts as one (Example
/// 6-16).
///
/// Rule 6.4.5 excludes a letter that is an item of an enclosed list. Rule
/// 6.4.8 excludes a letter touching grouping signs on both sides, and Rule
/// 6.4.9 says a grouping sign on one side only is treated as absent.
/// Example 6-30, `(;a, #2x, y .k z)`, shows all of these at once.
///
/// Nothing inside a superscript or subscript qualifies: the contracted
/// comma used there has no space after it (Examples 14-58 to 14-61).
fn is_single_letter(tokens: &[Token], i: usize) -> bool {
	let token = &tokens[i];
	if !matches!(token.kind, Kind::Letter { english: true, list_item: false }) || token.level != BASELINE {
		return false;
	}
	let opened = i > 0 && tokens[i - 1].kind == Kind::OpenGroup;
	let closed = tokens.get(i + 1).is_some_and(|t| t.kind == Kind::CloseGroup);
	if opened && closed {
		return false;
	}
	let before = tokens[..i].iter().rev().find(|t| t.kind != Kind::OpenGroup);
	let after = tokens[i + 1..].iter().find(|t| t.kind != Kind::CloseGroup);
	before.is_none_or(stands_apart) && after.is_none_or(stands_apart)
}

/// The lower-case English letter a token is, if it is one and nothing else.
fn plain_letter(token: &Token) -> Option<char> {
	match (token.kind, token.cells.as_slice()) {
		(Kind::Letter { english: true, .. }, [cell]) => Some(cell.to_ascii().to_ascii_lowercase()),
		_ => None,
	}
}

/// The longest function name that `letters` ends with and that is longer
/// than `at_least`, as the number of letters it takes up.
fn function_name_at_end(letters: &str, at_least: usize) -> Option<&'static str> {
	sym::FUNCTION_NAMES
		.iter()
		.copied()
		.filter(|name| name.len() > at_least && letters.ends_with(name))
		.max_by_key(|name| name.len())
}

/// Letters written side by side are the same cells as a function name they
/// spell (Rule 18.1 writes a function name as its letters), and print tells
/// the two apart only by its typeface. Where such letters stand as a
/// function name would, with a space, a script, a comma, a closing sign, or
/// nothing after them, a reader takes them for the function name. The same
/// happens to the letters a, r, c directly before `sin`, `cos`, or `tan`.
///
/// Returns the first of the letters and the name they are taken for.
fn function_lookalikes(tokens: &[Token]) -> Vec<(NodeId, &'static str)> {
	let mut found = Vec::new();
	// The letters of the run being followed, and the token it began at.
	let mut run = String::new();
	let mut began = 0;
	for i in 0..=tokens.len() {
		let token = tokens.get(i);
		let level = tokens.get(began).map(|t| t.level);
		if let Some(letter) = token.and_then(plain_letter)
			&& (run.is_empty() || token.map(|t| t.level) == level)
		{
			if run.is_empty() {
				began = i;
			}
			run.push(letter);
			continue;
		}
		if !run.is_empty() {
			let name = match token {
				Some(t) if t.kind == Kind::Function && Some(t.level) == level => {
					let own: String = t.cells.iter().map(|c| c.to_ascii().to_ascii_lowercase()).collect();
					run.push_str(&own);
					function_name_at_end(&run, own.len()).map(|name| (name, name.len() - own.len()))
				}
				Some(t) if Some(t.level) == level => matches!(
					t.kind,
					Kind::Enter(_)
						| Kind::Restate
						| Kind::NumericSubscript
						| Kind::Prime
						| Kind::Comparison
						| Kind::Comma { .. }
						| Kind::Punctuation
						| Kind::CloseQuote
						| Kind::Dash
						| Kind::CloseGroup
						| Kind::CloseIndicator
				)
				.then(|| function_name_at_end(&run, 0).map(|name| (name, name.len())))
				.flatten(),
				// The end, or a sign at another level, which a level
				// indicator comes before.
				_ => function_name_at_end(&run, 0).map(|name| (name, name.len())),
			};
			if let Some((name, letters)) = name {
				found.push((tokens[i - letters].node, name));
			}
			run.clear();
		}
		if let Some(letter) = token.and_then(plain_letter) {
			began = i;
			run.push(letter);
		}
	}
	found
}

/// Writes the tokens. `whole` is false if something in the tree was left
/// out of them.
fn emit(tokens: &[Token], levels: &Levels, encoding: BrailleEncoding, whole: bool) -> Writer {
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
		continues: false,
	};

	for (i, t) in tokens.iter().enumerate() {
		match t.kind {
			Kind::Enter(slot) => {
				let outer = e.pending.map(|(level, ..)| level);
				e.flush_pending();
				e.continues = outer.is_some_and(|outer| outer == e.levels.parent(t.level));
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
			Kind::FunctionSpace => {
				// Rule 18.4.1: a space after a function name, or after what
				// the name carries. Rule 18.4.3 leaves what comes next to
				// the other rules: a comparison sign makes its own space, a
				// comma takes none before it (Example 18-22), and neither
				// does a closing fraction indicator (Example 18-21), which
				// is taken here to hold for the other signs that close
				// something. Nothing is written at the end of the
				// expression, or where the script the name is in ends.
				e.flush_pending();
				let wanted = function_space_wanted(tokens, i);
				if let Some(ShapeSpacing::Between | ShapeSpacing::Unspaced { after_operand: true }) =
					shape_spacing(tokens, i)
				{
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							t.node,
							"a shape that stands for something omitted is spaced as that would be (Nemeth Rule \
							 17.10.2), and print does not say what it is; it was written as a sign of operation or part \
							 of a numeral would be",
						)
						.with_alternatives(&[
							"something that has spaces around it, as a sign of comparison or a word has",
						]),
					);
				}
				// A function name that ends a script of another function
				// name gets no space of its own, and the space after the
				// script that comes next reads as its.
				let outer_space_follows = tokens[i + 1..]
					.iter()
					.find(|n| !matches!(n.kind, Kind::Enter(_) | Kind::Restate))
					.is_some_and(|n| n.kind == Kind::FunctionSpace && n.level != t.level);
				if !wanted && outer_space_follows {
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							t.node,
							"this function name ends a superscript or subscript of another function name; the space \
							 after that script will be read as the space after this name, inside the script",
						)
						.with_alternatives(&["the space after the script, back at the level of the other name"]),
					);
				}
				if wanted {
					if let Some(kappa) = kappa_like_equals(&tokens[..i], true) {
						e.kappa_misread(kappa);
					}
					e.space(t.node);
					// Rule 14.8.4: this space keeps the level of the
					// function name in effect, and brings it back if the
					// name carried a superscript or a subscript.
					e.level = t.level;
				}
				continue;
			}
			Kind::BeforeWord { abbreviation } => {
				let opens_script = e.pending.is_some();
				let before = tokens[..i].iter().rev().find(|n| !n.kind.is_place());
				let spaced = matches!(e.last, Last::Start | Last::Space | Last::ListSpace);
				if !opens_script && !spaced && before.is_some_and(|before| space_before_word(before, abbreviation)) {
					e.word_space(t.node);
				}
				continue;
			}
			Kind::AfterWord { abbreviation, .. } => {
				e.flush_pending();
				if space_after_word(tokens, i, abbreviation) {
					e.word_space(t.node);
				}
				continue;
			}
			Kind::Ellipsis { in_function_script } => {
				// Rule 8.8.1: a space before the ellipsis, except where it
				// begins the expression or a script, or where a sign that
				// applies to it comes first: an opening grouping sign or
				// indicator (Rule 8.8.2), or a contracted comma, which stands
				// for a comma and its space (Rule 14.7). Rule 14.8.6: the
				// space preserves the level in effect, so it goes before any
				// level indicator.
				let applies = matches!(
					e.adjacent,
					Some(Kind::OpenGroup | Kind::Indicator | Kind::Comma { .. } | Kind::OpenQuote | Kind::Dash)
				);
				let mut spaced_before = false;
				if !matches!(e.last, Last::Start | Last::Space | Last::ListSpace) && !applies && e.pending.is_none() {
					e.space(t.node);
					spaced_before = true;
				}
				// Rule 20.1.1.c has that space after a sign of operation too.
				if spaced_before && let Some(not) = tokens[..i].last().filter(|before| before.kind == Kind::Not) {
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							not.node,
							"with the space that an ellipsis needs after it, this tilde looks like one that relates two things",
						)
						.with_alternatives(&["a tilde that means \"not\""]),
					);
				}
				if spaced_before && let Some(kappa) = kappa_like_equals(&tokens[..i], false) {
					e.kappa_misread(kappa);
				}
				// The space after a function name's scripts, straight before
				// the ellipsis.
				let after_function_space = e.last == Last::Space
					&& tokens[..i]
						.iter()
						.enumerate()
						.rev()
						.find(|(_, n)| !matches!(n.kind, Kind::Enter(_) | Kind::Restate))
						.is_some_and(|(k, n)| n.kind == Kind::FunctionSpace && shape_spacing(tokens, k).is_none());
				e.flush_pending();
				if t.level != e.level {
					e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
				}
				e.after_point = false;
				e.write(&t.cells, t.node, t.part, t.label);
				e.last = Last::Other;
				e.adjacent = Some(t.kind);
				// And a space after it, preserving the level again (Rule
				// 14.8.6), except before a comma or a closing sign or
				// indicator (Rule 8.8.2), or a comparison sign, which makes
				// its own. Where the script the ellipsis is in ends, the
				// level indicator follows it directly: a space there would
				// keep the script's level.
				let blank = t.cells == cells(nem::LONG_DASH.braille);
				let spaced = next_sign(tokens, i).is_some_and(|next| {
					next.level == t.level
						&& !next.kind.compares()
						// Examples 8-59 and 8-62.
						&& !(blank && matches!(next.kind, Kind::Prime | Kind::Factorial))
						&& !matches!(
							next.kind,
							Kind::Comma { .. }
								| Kind::Punctuation
								| Kind::CloseQuote
								| Kind::Dash
								| Kind::CloseGroup
								| Kind::CloseIndicator
								| Kind::EndComparison
						)
				});
				if spaced {
					e.space(t.node);
				}
				// In the scripts of a function name, a space after the
				// ellipsis and the space after the name's scripts (Rule
				// 18.4.1) are the same braille. The reader takes it for the
				// name's.
				let function_space = tokens[i + 1..]
					.iter()
					.position(|n| !matches!(n.kind, Kind::Enter(_) | Kind::Restate))
					.map(|k| i + 1 + k)
					.filter(|&k| tokens[k].kind == Kind::FunctionSpace && tokens[k].level != t.level);
				let followed_by_space = spaced || function_space.is_some_and(|k| function_space_wanted(tokens, k));
				if (in_function_script && (spaced_before || followed_by_space)) || after_function_space {
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							t.node,
							"this ellipsis is next to the scripts of a function name, and a space beside it will be \
							 read as the space after the function name's script",
						)
						.with_alternatives(&["a space beside the ellipsis that keeps the level (Nemeth Rule 14.8.6)"]),
					);
				}
				continue;
			}
			Kind::Dash => {
				// Rule 8.3.3 uses no punctuation indicator before a dash.
				e.flush_pending();
				if e.level != t.level {
					e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
				}
				e.guard_point(t.node);
				e.write(&t.cells, t.node, t.part, t.label);
				e.last = Last::Punctuation;
				e.adjacent = Some(t.kind);
				continue;
			}
			Kind::Punctuation | Kind::OpenQuote | Kind::CloseQuote => {
				let opens = t.kind == Kind::OpenQuote;
				// An opening quotation mark straight after something would
				// be read as a question mark.
				let before = tokens[..i].iter().rev().find(|n| !n.kind.is_place());
				if opens
					&& t.level == BASELINE
					&& e.pending.is_none()
					&& !matches!(e.last, Last::Start | Last::Space | Last::ListSpace)
					&& before.is_some_and(space_before_quote)
				{
					e.word_space(t.node);
				}
				let after_mark = matches!(e.adjacent, Some(Kind::Punctuation | Kind::OpenQuote | Kind::CloseQuote));
				let sequence = after_mark && e.level == t.level && e.pending.is_none();
				let begins = matches!(e.last, Last::Start | Last::Space | Last::ListSpace) && e.pending.is_none();
				let opens_script = e.pending.is_some();
				let literary = e.level == t.level
					&& (if opens { begins } else { follows_word(tokens, i) } || plain_before_dash(tokens, i));
				e.flush_pending();
				if literary {
					// Rule 8.3.2.
				} else if t.level != BASELINE && !sequence && !(opens_script && e.level == t.level) {
					// Rule 14.8.2: the punctuation indicator returns to the
					// baseline, unless the level is stated just before it
					// (Example 14-67).
					e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
				} else if t.level == BASELINE && opens_script {
					// Straight after the indicator of an empty script it
					// would be in the script.
					e.level_indicator(BASELINE, t.node, Part::Extra, level_label(BASELINE));
				}
				e.level = t.level;
				if begins && !opens {
					// Rule 8.3.1 uses no indicator here.
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							t.node,
							"with nothing before it, a mark of punctuation is the same braille as a digit",
						)
						.with_alternatives(&["the mark of punctuation"]),
					);
				} else if !sequence && !literary {
					// Rule 8.2, and Rule 8.3.4 for a mark after another.
					e.write(&[nem::DOTS456], t.node, Part::Extra, "punctuation indicator");
				}
				// Rule 24.1.g excepts the punctuation indicator.
				e.after_point = false;
				e.write(&t.cells, t.node, t.part, t.label);
				e.last = Last::Punctuation;
				e.adjacent = Some(t.kind);
				if opens {
					continue;
				}
				// A space as print has it: the tree does not say, so one is
				// left, except inside a time of day (Example 8-49). In a
				// script a space would return to the baseline (Rule 14.8.3).
				let next = next_sign(tokens, i).filter(|next| next.level == t.level);
				let colon = t.cells == cells(sign_for(PUNCTUATION, sym::COLON).map_or("", |sign| sign.braille));
				let time = colon
					&& tokens[..i].last().is_some_and(|n| n.kind == Kind::Number)
					&& tokens.get(i + 1).is_some_and(|n| n.kind == Kind::Number);
				let spaced = next.is_some_and(|next| {
					!next.kind.compares()
						&& !matches!(
							next.kind,
							Kind::Comma { .. }
								| Kind::Punctuation
								| Kind::CloseQuote
								| Kind::Dash
								| Kind::CloseGroup
								| Kind::CloseIndicator
								| Kind::EndComparison
								| Kind::Ellipsis { .. }
						)
						// A quotation is spaced from what follows as any
						// operand would be.
						&& !(t.kind == Kind::CloseQuote
							&& matches!(next.kind, Kind::Sign | Kind::Operation | Kind::Prime | Kind::Factorial))
				});
				// `f:(x, y)` (Example 8-47).
				let unspaced = colon && next.is_some_and(|next| next.kind == Kind::OpenGroup);
				if colon
					&& next.is_some_and(|n| {
						n.cells == cells(sign_for(COMPARISON_SIGNS, sym::EQUALS).map_or("", |s| s.braille))
					}) {
					e.w.diag_full(Diagnostic::for_node(
						DiagnosticCode::UnsupportedConstruct,
						t.node,
						"the code book has no example of \":=\"; it was written as a colon and an equals sign",
					));
				}
				if spaced && !time && !unspaced && t.level == BASELINE {
					e.space(t.node);
				}
				continue;
			}
			Kind::Comma { list } if t.level == BASELINE => {
				// Rule 14.8.2: a comma ends the effect of any level
				// indicator, so no baseline indicator is written before it.
				// Rule 24.1.g: nor is anything needed after a decimal point.
				e.flush_pending();
				e.level = BASELINE;
				e.after_point = false;
				// Rule 8.3.2: after a word, the comma is the literary one
				// (Example 8-35).
				// And so it is after the closing mark of a quotation that
				// ends in one.
				let quoted = tokens[..i].iter().rev().take(16).take_while(|t| t.kind == Kind::CloseQuote).count();
				let literary = follows_word(tokens, i - quoted);
				let comma = if literary { &[nem::LITERARY_COMMA][..] } else { &t.cells };
				e.write(comma, t.node, t.part, t.label);
				e.last = Last::Other;
				e.adjacent = Some(t.kind);
				// Rule 8.6.2: a space after a comma that separates items.
				// A comma with nothing after it, or only the end of what it
				// is inside, separates nothing yet.
				let next = next_sign(tokens, i);
				let separates = next.is_some_and(|next| {
					!matches!(
						next.kind,
						Kind::CloseGroup
							| Kind::CloseIndicator
							| Kind::EndComparison
							| Kind::Punctuation
							| Kind::CloseQuote
							| Kind::Dash
					)
				});
				// Dot 6 before a fraction line or a closing fraction
				// indicator is how a complex fraction's are written (Rule
				// 13.6), so a comma there is read as part of one.
				if let Some(next) = next
					&& !literary
					&& next.kind == Kind::CloseIndicator
					&& next.cells.first().is_some_and(|&c| matches!(c, nem::FRACTION_LINE | nem::NUMERIC | nem::DOT6))
				{
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							t.node,
							"a comma directly before a fraction line or a closing fraction indicator is the same braille \
							 as a complex-fraction indicator, which is how it will be read",
						)
						.with_alternatives(&["a comma at the end of the numerator or denominator"]),
					);
				}
				if separates {
					e.space(t.node);
					if list {
						e.last = Last::ListSpace;
					}
				}
				continue;
			}
			_ => {}
		}

		// A sign that is modified is all one sign with its indicators.
		// And no space goes between a sign of comparison and an indicator
		// that applies to it (Rule 21.13).
		let in_sign = matches!(e.adjacent, Some(Kind::Modifies { .. }))
			|| i.checked_sub(1)
				.is_some_and(|before| matches!(tokens[before].part, Part::Before(Slot::Under | Slot::Over)));
		if t.kind.compares() && !in_sign {
			let side_by_side = e.adjacent == Some(Kind::Comparison)
				&& e.pending.is_none()
				&& e.level == BASELINE
				&& t.level == BASELINE;
			if side_by_side {
				// Rule 24.1.f: two comparison signs printed side by side.
				e.write(&[nem::DOT5], t.node, Part::Extra, "multipurpose indicator");
				e.adjacent = None;
				e.last = Last::Other;
			} else if !matches!(e.last, Last::Start | Last::Space | Last::ListSpace)
				&& !matches!(e.adjacent, Some(Kind::OpenGroup | Kind::OpenQuote))
			{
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
		let stated = e.pending.is_some() || t.level != e.level;
		e.flush_pending();
		if t.level != e.level {
			e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
		}

		match t.kind {
			Kind::Modifies { .. } => {
				// It keeps what follows it out of a numeral (Rule 24.1.g).
				e.after_point = false;
				if !stated && t.level != BASELINE {
					// Rule 15.7: the level is stated again before the
					// multipurpose indicator, which would otherwise return
					// to the baseline.
					e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
				}
			}
			Kind::Number => {
				if t.cells.first().is_some_and(|&c| nem::cell_digit(c).is_some()) {
					e.after_point = false;
				} else {
					e.guard_point(t.node);
				}
				if matches!(e.last, Last::Start | Last::Space | Last::LeadingMinus | Last::Punctuation) {
					// Rule 3.3.1: at the start, after a space, and after a
					// minus sign that is itself at the start or after a
					// space. Rule 3.3.2: after a mark of punctuation, and a
					// minus sign after one. Rule 3.4.1: nowhere else. Rule 3.5.2: and not
					// at the beginning of an item in an enclosed list.
					e.write(&[nem::NUMERIC], t.node, Part::Extra, "numeric indicator");
				} else if e.level == BASELINE
					&& matches!(e.adjacent, Some(Kind::Shape { .. }))
					&& tokens[..i].iter().rev().find(|n| !n.kind.is_place()).is_some_and(is_polygon)
				{
					e.write(&[nem::DOT5], t.node, Part::Extra, "multipurpose indicator");
				} else if e.level == BASELINE
					&& matches!(e.adjacent, Some(Kind::Letter { .. } | Kind::NumericSubscript | Kind::Prime))
				{
					// Rule 24.1.b: a numeral after a letter would otherwise
					// read as its subscript. Rule 24.1.c: likewise after a
					// numeric subscript. After a primed letter a numeral is
					// also its subscript (Example 14-39); the book shows no
					// numeral after a prime that is not, and this does the
					// same as after a letter.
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
			Kind::Not => {
				e.guard_point(t.node);
				if e.adjacent == Some(Kind::Not) {
					// Rule 24.1.k. Without it this would be a double tilde.
					e.separate(t.node, "a tilde directly after another");
				}
			}
			// Rule 24.1.g: the contracted comma is a comma.
			Kind::Comma { .. } => e.after_point = false,
			Kind::Letter { .. } => {
				e.guard_point(t.node);
				// A letter is a "single letter" by what stands around it in
				// print. If part of the expression could not be written,
				// what remains says nothing about that, and no indicator is
				// added on the strength of it.
				if whole && is_single_letter(tokens, i) {
					e.write(&[nem::SUBSCRIPT], t.node, Part::Extra, "English-letter indicator");
				}
			}
			Kind::Word { letter } => {
				e.guard_point(t.node);
				// Rule 10.3. In a superscript or subscript the indicator
				// would be taken for part of a level indicator, and the code
				// book has no example of one there, so it is left out.
				if letter && t.level == BASELINE {
					e.write(&[nem::SUBSCRIPT], t.node, Part::Extra, "English-letter indicator");
				}
			}
			_ => e.guard_point(t.node),
		}
		// A bar with scripts, "evaluated at", is taller than the bars of an
		// absolute value before it, and is kept from them in the same way
		// (Example 24-22).
		let bar = cells(nem::BAR.braille);
		let scripted = t.kind == Kind::Operation && tokens.get(i + 1).is_some_and(|n| matches!(n.kind, Kind::Enter(_)));
		if (t.kind == Kind::OpenGroup || scripted)
			&& t.cells == bar
			&& e.adjacent == Some(Kind::CloseGroup)
			&& tokens[..i].last().is_some_and(|before| before.cells == bar)
		{
			// Rule 24.1.i.
			e.separate(t.node, "a left vertical bar directly after a right one");
		}

		if matches!(t.kind, Kind::Number | Kind::NumericSubscript) {
			for (k, cell) in t.cells.iter().enumerate() {
				let label = match *cell {
					nem::DOTS46 => "decimal point",
					nem::DOT6 => "comma",
					_ => t.label,
				};
				e.write(&[*cell], t.node, Part::Char(k as u32), label);
			}
		} else if let (Kind::Word { .. }, Part::Char(mut at)) = (t.kind, t.part) {
			for cell in &t.cells {
				// A capitalization indicator goes with the letter after it.
				e.write(&[*cell], t.node, Part::Char(at), t.label);
				at += u32::from(*cell != nem::DOT6);
			}
		} else {
			e.write(&t.cells, t.node, t.part, t.label);
		}

		let leading_minus =
			matches!(e.last, Last::Start | Last::Space | Last::Punctuation) && t.kind == Kind::Sign && t.cells == minus;
		e.last = if leading_minus { Last::LeadingMinus } else { Last::Other };
		e.adjacent = Some(t.kind);
		e.after_point = matches!(t.kind, Kind::Number | Kind::NumericSubscript) && t.cells.last() == Some(&nem::DOTS46);

		let sign_goes_on = tokens.get(i + 1).is_some_and(|n| matches!(n.part, Part::Before(Slot::Under | Slot::Over)));
		if t.kind == Kind::EndComparison || (t.kind == Kind::Comparison && !sign_goes_on) {
			// Rule 21.13 again: a space after the sign, except before a
			// grouping sign. Nothing is written at the very end, and a
			// comparison sign that follows makes its own arrangements. This
			// space leaves the level alone (Rule 14.8.7).
			// Nor is a space written before a comma (Example 18-22).
			let next = next_sign(tokens, i).map(|n| n.kind);
			if !matches!(
				next,
				None | Some(Kind::CloseGroup | Kind::Comma { .. } | Kind::Punctuation | Kind::CloseQuote)
			) && !next.is_some_and(Kind::compares)
			{
				e.space(t.node);
			}
		}
	}
	e.flush_pending();
	e.w
}

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let split = double_bars::split(tree);
	let mut lin = Linearizer {
		tokens: Vec::new(),
		levels: Levels::new(),
		problems: Vec::new(),
		ambiguities: Vec::new(),
		unclosed_bars: Vec::new(),
		late_bars: Vec::new(),
		inner_bars: Vec::new(),
		spaced_bars: Vec::new(),
		close_unclosed: options.nemeth.unclosed == Unclosed::Close,
		// Splitting double bars makes the tree taller.
		max_height: options.limits.max_tree_height() + (split.depth() - tree.depth()),
		list_row: false,
		in_list: false,
		owed_space: None,
		owed_word: None,
		in_function_script: false,
		place: Place::default(),
		digits_follow: false,
		after_scripts: false,
		limited: false,
		doubtful: double_bars::doubtful(tree),
	};
	match split.row_items() {
		Some(items) => lin.row(items, BASELINE, 0, 1),
		None => {
			lin.node(&split, None, BASELINE, 0, 1);
			lin.settle_function_space();
		}
	}
	// A bar with no partner is read as still open only if nothing but the end
	// comes after what it holds.
	for (node, end) in std::mem::take(&mut lin.unclosed_bars) {
		if lin.tokens[end..].iter().any(|t| !t.cells.is_empty()) {
			lin.bars_misread(node);
		}
	}
	for (node, end) in std::mem::take(&mut lin.late_bars) {
		if lin.tokens[end..].iter().all(|t| t.cells.is_empty()) {
			lin.bar_misread(node);
		}
	}
	for (node, end) in std::mem::take(&mut lin.inner_bars) {
		let next = lin.tokens[end..].iter().find(|t| !t.cells.is_empty());
		if next.is_some_and(|t| {
			t.kind.compares()
				|| matches!(t.kind, Kind::Comma { .. } | Kind::CloseGroup | Kind::CloseIndicator | Kind::EndComparison)
		}) {
			lin.bar_misread(node);
		}
	}
	for (node, end) in std::mem::take(&mut lin.spaced_bars) {
		let next = lin.tokens[end..].iter().find(|t| !t.cells.is_empty());
		if next.is_some_and(|t| {
			t.kind.compares() || matches!(t.kind, Kind::Ellipsis { .. } | Kind::Comma { .. } | Kind::CloseGroup)
		}) {
			lin.ambiguities.push(
				Diagnostic::for_node(
					DiagnosticCode::AmbiguousSymbol,
					node,
					"with a space before it and one due after it, this vertical bar will be read as \"such that\"",
				)
				.with_alternatives(&["the single bar that was meant"]),
			);
		}
	}
	let whole = lin.problems.is_empty();
	let mut w = emit(&lin.tokens, &lin.levels, options.nemeth.output, whole);
	for (code, node, message) in lin.problems {
		w.diag(code, node, message);
	}
	for diagnostic in lin.ambiguities {
		w.diag_full(diagnostic);
	}
	for node in numerals_like_greater(&lin.tokens) {
		let message = "the numeral .1 between a vertical bar and a space is the same braille as a greater-than sign, which \
		               is how it will be read";
		let diagnostic = Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, node, message);
		w.diag_full(diagnostic.with_alternatives(&["the numeral .1"]));
	}
	for node in tildes_like_compounds(&lin.tokens) {
		w.diag_full(
			Diagnostic::for_node(
				DiagnosticCode::AmbiguousSymbol,
				node,
				"a tilde and kappa here are the same braille as a tilde with an equals sign under it, which is how they \
				 will be read",
			)
			.with_alternatives(&["a tilde that means \"not\", and the Greek letter kappa"]),
		);
	}
	for (node, name) in function_lookalikes(&lin.tokens) {
		w.diag_full(
			Diagnostic::for_node(
				DiagnosticCode::AmbiguousSymbol,
				node,
				format!(
					"letters written side by side here are the same braille as the function name {name:?}, which is \
					 how they will be read"
				),
			)
			.with_alternatives(&["the letters, each on its own"]),
		);
	}
	let mut rendered = w.finish(Notation::Nemeth);
	// Words are read as words by what is around them, so whether these will
	// be is found by reading them. Enough letters side by side may be taken
	// for one.
	// Anything else is reported only if it is read as something different.
	let words = lin.tokens.iter().any(|t| matches!(t.kind, Kind::Word { .. })) || letters_like_word(&lin.tokens);
	let notices = if words || lin.doubtful { Notices::Report } else { Notices::Ignore };
	if whole {
		read_back(tree, &mut rendered, options, notices, super::parser::parse);
	}
	rendered
}

/// True if enough letters stand side by side to be taken for a word.
fn letters_like_word(tokens: &[Token]) -> bool {
	let mut run = 0;
	tokens.iter().filter(|t| !matches!(t.kind, Kind::FunctionSpace)).any(|t| {
		let letters = match t.kind {
			Kind::Letter { english: true, .. } => 1,
			Kind::Function => t.cells.len(),
			_ => 0,
		};
		run = if letters == 0 { 0 } else { run + letters };
		run >= 4
	})
}
