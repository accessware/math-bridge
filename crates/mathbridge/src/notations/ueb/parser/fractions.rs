//! Fractions and radicals, which open and close with indicators (GTM 7 and 8).

use super::{Diagnostic, DiagnosticCode, Node, NodeKind, Open, Parser, Part, Slot, Span, ueb};

impl Parser<'_> {
	pub(super) fn fraction(&mut self, depth: usize) -> Node {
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

	pub(super) fn radical(&mut self, depth: usize) -> Node {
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
}
