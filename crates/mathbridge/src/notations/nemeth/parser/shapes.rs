//! Shapes (Rule 17).

use super::{
	COMPARISON_SIGNS, Cell, Diagnostic, DiagnosticCode, FrameKind, Owed, Parser, Sign, ends_operand, letters, nem, sym,
};

impl<'a> Parser<'a> {
	/// The shape at `i`, if it is one this crate knows and nothing after it says that it is part of a longer sign.
	pub(super) fn shape_at(&self, i: usize) -> Option<&'static Sign> {
		let sign = self.sign_at(i, nem::SHAPES)?;
		let j = i + sign.braille.len();
		// An arrow with one barb, or whose shaft is still to come. But a bar that closes, or a factorial sign that something ends after, is no part of one.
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

	/// True if the `s` at `j`, after the shape at `i`, is its plural ending (Rule 17.9). Between two things the shape stands for something omitted, and it is a letter.
	fn plural_at(&self, i: usize, j: usize) -> bool {
		let spaced = i > 0 && self.is_blank(i - 1);
		let between = !spaced && self.stack.last().is_some_and(|top| ends_operand(&top.items));
		self.ascii(j) == Some('S') && !between
	}

	/// True if dots 4-6 at `j` changes the structure of the shape before it (Rule 17.4), as in `$[.r]`. In a radical the termination indicator is the radical's.
	fn modified_shape_at(&self, j: usize) -> bool {
		// None of the changes has more than two letters.
		let letters = (j + 1..j + 4).take_while(|&k| self.cell(k).and_then(letters::cell_letter).is_some()).count();
		self.cell(j) == Some(nem::DOTS46)
			&& matches!(letters, 1 | 2)
			&& self.cell(j + 1 + letters) == Some(nem::TERMINATION)
			&& !self.stack.iter().any(|f| matches!(f.kind, FrameKind::Radical { .. } | FrameKind::Modifier(_)))
	}

	pub(super) fn shape(&mut self, i: usize, sign: &'static Sign) -> usize {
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

	/// What begins with the shape indicator and is not an arrow or a shape this crate knows: another arrow (Rule 22), or another shape (Rule 17).
	pub(super) fn other_shape(&mut self, i: usize) -> usize {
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

	/// Where a shape this crate does not read ends: one with a plural ending, a change to its structure, or something inside it, and a regular polygon of any number of sides.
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
}
