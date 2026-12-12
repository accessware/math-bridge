//! Which way a vertical bar faces.
//!
//! The bars of an absolute value look the same on both sides, in print, in
//! LaTeX's `|`, and in Nemeth, so a reader has to work out which are left
//! bars and which are right ones. Every reader here does it the same way,
//! from left to right: a bar closes if the nearest thing open is a pair of
//! bars and something stands between them that can end there, and otherwise
//! it opens. That reads `|x|+|y|`, `||x|-|y||`, and `|x||y|` as people do.
//!
//! The writers use the same functions to foresee how what they write will be
//! read, so that they can write something else, or say so, where it would
//! not be read as it is in the tree.

use crate::{
	symbols::{BAR, OperatorClass, is_function_name, operator_class},
	tree::{Node, NodeKind},
};

/// What a message offers as the other meanings of a vertical bar.
pub(crate) const OTHER_MEANINGS: &str =
	"a single vertical bar (\"divides\", \"such that\", \"given\", or \"evaluated at\"), which is not supported";

/// The message for a bar that is not one of a pair.
pub(crate) const SINGLE_BAR: &str = "a vertical bar that is not one of a pair is not supported; it was kept as a sign";

pub(crate) fn is_bar(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Operator(op) if op == BAR)
}

/// True for a closed pair of bars.
pub(crate) fn is_bar_group(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Group { open, close: Some(close), .. } if open == BAR && close == BAR)
}

/// True if `items` end in something a right bar could follow: an operand,
/// or a sign that ends one.
pub(crate) fn ends_operand(items: &[Node]) -> bool {
	items.iter().rev().find_map(ending).unwrap_or(false)
}

/// Whether `node` ends an operand, or nothing if it leaves no mark.
fn ending(node: &Node) -> Option<bool> {
	match &node.kind {
		NodeKind::Row(items) => items.iter().rev().find_map(ending),
		NodeKind::Operator(op) if op == BAR => Some(false),
		NodeKind::Operator(op) => match operator_class(op) {
			OperatorClass::Invisible => None,
			OperatorClass::Sign
			| OperatorClass::Operation
			| OperatorClass::Comparison
			| OperatorClass::Separator
			| OperatorClass::Open => Some(false),
			_ => Some(true),
		},
		_ => Some(true),
	}
}

/// For a left bar that comes after `before`: true if the bars so far could
/// as well be paired differently. `|a|b|c|` is the product of `|a|`, `b`,
/// and `|c|`, or the absolute value of `a|b|c`. That needs an operand
/// standing directly against the bars on both of its sides.
pub(crate) fn could_pair_otherwise(before: &[Node]) -> bool {
	let Some(last) = before.iter().rposition(is_bar_group) else { return false };
	let mut place = Place::default();
	before[last..].iter().for_each(|item| place.pass(item));
	place.doubtful()
}

/// True if `node` is a function name, or one with scripts.
pub(crate) fn is_function_base(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Identifier(name) => is_function_name(name),
		NodeKind::Scripts { base, .. } => is_function_base(base),
		_ => false,
	}
}

/// What has come since the last closed pair of bars in a row.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SinceBars {
	/// There has been no such pair, or what came next was a sign.
	#[default]
	Apart,
	/// Nothing.
	Nothing,
	/// An operand, directly after the bars.
	Operand,
}

/// What is known about a place in a row from what comes before it. Kept up
/// item by item, so that a long row is gone through once.
#[derive(Clone, Copy, Default)]
pub(crate) struct Place {
	/// Directly between two bars, with no other construct around it.
	pub(crate) in_bars: bool,
	/// After something a right bar could follow.
	pub(crate) after_operand: bool,
	/// After a function name, or one with scripts.
	pub(crate) after_function: bool,
	since_bars: SinceBars,
}

impl Place {
	/// The beginning of what a group opened by `open` holds.
	pub(crate) fn inside(open: &str) -> Place {
		Place { in_bars: open == BAR, ..Place::default() }
	}

	/// Moves on past `item`.
	pub(crate) fn pass(&mut self, item: &Node) {
		self.after_operand = ending(item).unwrap_or(self.after_operand);
		self.after_function = is_function_base(item);
		let sign = matches!(&item.kind, NodeKind::Operator(op) if operator_class(op) != OperatorClass::Ellipsis);
		self.since_bars = match self.since_bars {
			_ if is_bar_group(item) => SinceBars::Nothing,
			SinceBars::Nothing if !sign => SinceBars::Operand,
			SinceBars::Nothing => SinceBars::Apart,
			other => other,
		};
	}

	/// Directly after a closed pair of bars.
	pub(crate) fn after_bars(&self) -> bool {
		self.since_bars == SinceBars::Nothing
	}

	/// A left bar here could be paired in another way: see
	/// [`could_pair_otherwise`].
	pub(crate) fn doubtful(&self) -> bool {
		self.since_bars == SinceBars::Operand && self.after_operand
	}
}
