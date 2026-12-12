//! What is printed directly over and under an item: GTM 7.9 and 12.
//!
//! A bar, a dot, and the like are signs written after the item. Anything else
//! comes after an indicator, as a script does. Two on the same item need
//! grouping indicators to show which applies first (GTM 12.2), except that what
//! is under and what is over a sum are written one after the other (GTM 7.9).

use super::Parser;
use crate::{
	bars::is_function_base,
	diag::{Diagnostic, DiagnosticCode},
	map::Part,
	modified::{Modifiers, enlarged, layers, modify},
	symbols::{OperatorClass, is_primes, operator_class},
	text::Span,
	tree::{Node, NodeId, NodeKind, Slot},
	ueb::symbols::{self as ueb, MARKS_OVER, MARKS_UNDER, Sign},
};

impl Parser<'_> {
	/// The bar, dot, or the like at `i`, and where it goes.
	fn mark_at(&self, i: usize) -> Option<(Slot, &'static Sign)> {
		let under = self.sign_at(i, MARKS_UNDER).map(|sign| (Slot::Under, sign));
		under.or_else(|| self.sign_at(i, MARKS_OVER).map(|sign| (Slot::Over, sign)))
	}

	fn place_at(&self, i: usize) -> Option<Slot> {
		if self.matches(i, ueb::DIRECTLY_BELOW) {
			Some(Slot::Under)
		} else {
			self.matches(i, ueb::DIRECTLY_ABOVE).then_some(Slot::Over)
		}
	}

	/// True if what is at `i` goes over or under the item before it.
	pub(super) fn modifies_at(&self, i: usize) -> bool {
		self.place_at(i).is_some() || self.mark_at(i).is_some()
	}

	/// True if what is at `i` is digits in grouping indicators, with
	/// something over or under them. A numeral can begin before them, as in
	/// GTM 12.1.
	pub(super) fn modified_digits_at(&self, mut i: usize) -> bool {
		let start = i;
		while self.at(i, ueb::GROUPING_OPEN) {
			i += 1;
		}
		if i == start || !self.at(i, ueb::NUMERIC) {
			return false;
		}
		i += 1;
		let digits = i;
		while self.cell(i).is_some_and(|c| ueb::cell_digit(c).is_some() || c == ueb::POINT || c == ueb::COMMA) {
			i += 1;
		}
		if i == digits || !self.at(i, ueb::GROUPING_CLOSE) {
			return false;
		}
		i += 1;
		while self.at(i, ueb::GRADE1) {
			i += 1;
		}
		self.modifies_at(i)
	}

	/// Reads what goes over or under the last of `items`.
	pub(super) fn modifier(&mut self, items: &mut Vec<Node>, after_space: bool, depth: usize) {
		let mark = self.mark_at(self.pos);
		let Some(slot) = self.place_at(self.pos).or(mark.map(|(slot, _)| slot)) else { return };
		let count = mark.map_or(2, |(_, sign)| sign.braille.len());
		// Marks need grouping indicators too, one pair for each more, so as many
		// of them as there can be levels is enough.
		let full = items.last().is_some_and(|last| match &last.kind {
			NodeKind::Modified { under, over, .. } => {
				let row = if slot == Slot::Under { under } else { over };
				row.as_deref().and_then(Node::row_items).is_some_and(|row| row.len() > self.sink.max_depth())
					&& mark.is_some()
			}
			_ => false,
		});
		if full || depth >= self.sink.max_depth() {
			self.begin_symbol();
			let node = self.too_deep(count);
			self.put_back(items, node);
			return;
		}
		let start = self.here();
		let takes = items.last().is_some_and(|last| match &last.kind {
			NodeKind::Operator(op) => {
				self.sealed == Some(last.id)
					|| !matches!(operator_class(op), OperatorClass::Separator | OperatorClass::Open)
			}
			_ => true,
		});
		let base = if takes && !after_space { items.pop() } else { None };
		if base.is_none()
			&& let Some((_, sign)) = mark
		{
			let stray = if self.in_grade1() {
				self.begin_symbol();
				let message = format!("a {} with nothing before it", sign.name);
				self.unknown(count, DiagnosticCode::UnexpectedToken, message)
			} else {
				self.unsupported()
			};
			items.push(stray);
			return;
		}
		if let Some(base) = &base {
			self.check_grouped(base, Some((slot, mark.is_some())), self.span(self.pos, self.pos + count));
		}
		let base = self.checked_base(items, base, start, depth);
		let start = self.sink.span(base.id).start;
		let from = self.sink.mark();
		let id = self.sink.fresh();
		let (row, unclosed) = if let Some((_, sign)) = mark {
			let grade1 = self.begin_symbol();
			let operator = self.operator(count, sign.print, sign.name);
			let span = self.sink.span(operator.id);
			if let Some(contraction) = ueb::mark_contraction(sign) {
				self.needs_grade1(grade1, span, &format!("a {}", sign.name), contraction);
			}
			self.letter_end = None;
			(self.sink.node(NodeKind::Row(vec![operator]), span), None)
		} else {
			self.level_and_item(id, slot, depth)
		};
		let span = Span::new(start, self.here());
		let node = match unclosed {
			None => {
				let (under, over) = if slot == Slot::Under { (Some(row), None) } else { (None, Some(row)) };
				modify(&mut self.sink, from, id, base, Modifiers { under, over, open: None }, span)
			}
			Some(_) => self.unfinished_modifier(from, id, base, row, slot, span),
		};
		let mut node = self.sink.item(node, depth);
		enlarge(&mut node);
		self.sealed = None;
		self.placed = mark.is_none().then_some((node.id, slot));
		items.push(node);
	}

	/// Puts `row`, whose grouping indicators are not closed, in the place
	/// `slot` of `base` if that is free, or of a new node.
	fn unfinished_modifier(&mut self, from: usize, id: NodeId, base: Node, row: Node, slot: Slot, span: Span) -> Node {
		let row = Some(Box::new(row));
		let open = Some(slot);
		match base {
			Node { id: whole, kind: NodeKind::Modified { base, under: None, over: over @ Some(_), open: None } }
				if slot == Slot::Under =>
			{
				self.sink.reassign(from, id, whole);
				self.sink.node_with(whole, NodeKind::Modified { base, under: row, over, open }, span)
			}
			Node { id: whole, kind: NodeKind::Modified { base, under: under @ Some(_), over: None, open: None } }
				if slot == Slot::Over =>
			{
				self.sink.reassign(from, id, whole);
				self.sink.node_with(whole, NodeKind::Modified { base, under, over: row, open }, span)
			}
			base => {
				let (under, over) = if slot == Slot::Under { (row, None) } else { (None, row) };
				self.sink.node_with(id, NodeKind::Modified { base: Box::new(base), under, over, open }, span)
			}
		}
	}

	/// Reports `base` if it is not in grouping indicators and should be. What
	/// comes next is at `span`: a modifier, in a place and either a mark or
	/// not, or else a script.
	pub(super) fn check_grouped(&mut self, base: &Node, modifier: Option<(Slot, bool)>, span: Span) {
		if self.sealed == Some(base.id) {
			return;
		}
		let placed = self.placed.filter(|&(id, _)| id == base.id).map(|(_, slot)| slot);
		let alternative = match &base.kind {
			NodeKind::Scripts { sub: None, sup: Some(sup), .. } if is_primes(sup) => return,
			NodeKind::Scripts { .. } if modifier.is_some() => "on only what is in the last superscript or subscript",
			NodeKind::Modified { .. } => match (placed, modifier) {
				// GTM 7.9, the sum.
				(Some(before), Some((slot, false))) if before != slot => return,
				(Some(_), _) => "on only what is over or under the expression",
				(None, _) => {
					let message = "two indicators on one item need braille grouping indicators around it and the \
					               first (GTM 12.2)";
					self.sink.diag(DiagnosticCode::MissingIndicator, span, message);
					return;
				}
			},
			_ if matches!(modifier, Some((_, true))) && is_function_base(base) => "on only the last letter of the name",
			_ => return,
		};
		let message = "read as applying to the whole of what is before it, which should be in braille grouping \
		               indicators (GTM 12.2)";
		let diagnostic =
			Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, message).with_alternatives(&[alternative]);
		self.sink.diag_full(diagnostic);
	}

	/// Reads two or three dots in grouping indicators, which are one sign in
	/// print (GTM 12.1, `x.9<44>`).
	pub(super) fn dots(&mut self, owner: NodeId, slot: Slot) -> Option<Node> {
		let inside = |braille: &str| {
			self.at(self.pos, ueb::GROUPING_OPEN)
				&& self.matches(self.pos + 1, braille)
				&& self.at(self.pos + 1 + braille.len(), ueb::GROUPING_CLOSE)
		};
		let sign = ueb::DOTS.iter().find(|sign| inside(sign.braille))?;
		let grade1 = self.begin_symbol();
		let opening = self.take(1, owner, Part::Extra, "opening braille grouping indicator");
		self.needs_grade1(grade1, opening, "an opening braille grouping indicator", "gh");
		let dots = self.operator(sign.braille.len(), sign.print, sign.name);
		self.close_grouping(owner, Part::After(slot));
		Some(dots)
	}
}

/// Print has one sign for a sum and another for the letter sigma, and braille
/// does not. With limits it is a sum.
fn enlarge(node: &mut Node) {
	let large = {
		let (base, unders, overs) = layers(node);
		enlarged(base, unders.into_iter().chain(overs))
	};
	if let Some(large) = large {
		replace_base(node, large);
	}
}

/// Makes the innermost base of `node` the sign `op`.
fn replace_base(node: &mut Node, op: &str) {
	match &mut node.kind {
		NodeKind::Modified { base, .. } => replace_base(base, op),
		kind => *kind = NodeKind::Operator(op.to_string()),
	}
}
