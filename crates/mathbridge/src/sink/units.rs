//! Units with a slash between them, such as `m/s` in a text.
//!
//! Braille writes no slash inside a word. GTM 2.10 writes `km/h` as a unit, the slash, and a unit, and Nemeth Examples 4-15, 20-46, and 20-48 write `mi/h`, `joule/sec`, and `mi/hr` the same way. So a slash in a text that is one word, with a letter on each side, splits the text, and becomes a sign of its own, as in `\mathrm{m}/\mathrm{s}`. That is done here, for every notation, so that the tree is the same whichever one the text came from. Print shows the two the same.
//!
//! A text of several words is prose, as in `\text{if a/b then}`, and keeps its slash.

use std::collections::HashMap;

use super::Sink;
use crate::{
	map::Part,
	symbols::SLASH,
	text::Span,
	tree::{Node, NodeId, NodeKind},
};

impl Sink<'_> {
	/// Splits the texts in `root` and below it at their slashes, where each is an item of a row or the base of one.
	pub(super) fn split_units(&mut self, root: &mut Node) {
		let mut any = false;
		root.walk(&mut |node| any |= text_of(node).is_some_and(|text| !slashes(text).is_empty()));
		if any {
			// Splitting gives segments to other nodes, but moves none, so where each one is stays the same.
			let by_node = self.segments_by_node();
			self.split_units_in(root, &by_node);
		}
	}

	fn split_units_in(&mut self, node: &mut Node, by_node: &HashMap<NodeId, Vec<usize>>) {
		for child in node.children_mut() {
			self.split_units_in(child, by_node);
		}
		let NodeKind::Row(items) = &mut node.kind else { return };
		if !items.iter().any(|item| text_of(item).is_some_and(|text| !slashes(text).is_empty())) {
			return;
		}
		for mut item in std::mem::take(items) {
			match &mut item.kind {
				NodeKind::Text(text) => {
					let text = std::mem::take(text);
					items.extend(self.pieces(item.id, text, by_node));
				}
				NodeKind::Scripts { base, .. } if matches!(base.kind, NodeKind::Text(_)) => {
					let NodeKind::Text(text) = std::mem::replace(&mut base.kind, NodeKind::Row(Vec::new())) else {
						unreachable!()
					};
					let mut pieces = self.pieces(base.id, text, by_node);
					// What a script is on is the last unit: the square in `m/s^2` is on the seconds.
					let last = pieces.pop().expect("there is always a piece");
					let start = self.span(last.id).start;
					**base = last;
					items.extend(pieces);
					let id = item.id.0 as usize;
					self.spans[id].start = self.spans[id].start.max(start);
					items.push(item);
				}
				_ => items.push(item),
			}
		}
	}

	/// The text `text` of node `id`, as the texts between its slashes with the slashes between them. The first keeps `id`, and each takes the segments of its own characters. If a slash has no segment of its own, as no parser leaves one, the text is kept whole.
	fn pieces(&mut self, id: NodeId, text: String, by_node: &HashMap<NodeId, Vec<usize>>) -> Vec<Node> {
		let whole = self.span(id);
		let at = slashes(&text);
		let own: &[usize] = by_node.get(&id).map_or(&[], Vec::as_slice);
		let spans: Option<Vec<Span>> = at
			.iter()
			.map(|&i| {
				own.iter()
					.map(|&k| &self.segments[k])
					.find(|seg| seg.part == Part::Char(char_index(i)))
					.map(|seg| seg.span)
			})
			.collect();
		let Some(slash_spans) = spans.filter(|_| !at.is_empty()) else {
			return vec![self.node_with(id, NodeKind::Text(text), whole)];
		};
		let chars: Vec<char> = text.chars().collect();
		let mut ids = vec![id];
		ids.extend((0..at.len()).map(|_| self.fresh()));
		let slash_ids: Vec<NodeId> = (0..at.len()).map(|_| self.fresh()).collect();
		for &index in own {
			let seg = &mut self.segments[index];
			if let Part::Char(k) = seg.part {
				let k = k as usize;
				if let Some(n) = at.iter().position(|&i| i == k) {
					seg.node = slash_ids[n];
					seg.part = Part::Atom;
					seg.label = "slash";
					continue;
				}
				let piece = at.iter().filter(|&&i| i < k).count();
				let start = if piece == 0 { 0 } else { at[piece - 1] + 1 };
				seg.node = ids[piece];
				seg.part = Part::Char(char_index(k - start));
			} else {
				seg.node = ids[slash_spans.iter().filter(|span| span.start < seg.span.start).count()];
			}
		}
		let mut nodes = Vec::with_capacity(2 * at.len() + 1);
		for (piece, &piece_id) in ids.iter().enumerate() {
			let from = if piece == 0 { 0 } else { at[piece - 1] + 1 };
			let to = at.get(piece).copied().unwrap_or(chars.len());
			let start = if piece == 0 { whole.start } else { slash_spans[piece - 1].end };
			let end = slash_spans.get(piece).map_or(whole.end, |span| span.start);
			let words = chars[from..to].iter().collect();
			nodes.push(self.node_with(piece_id, NodeKind::Text(words), Span::new(start, end)));
			if let Some(&slash) = slash_ids.get(piece) {
				nodes.push(self.node_with(slash, NodeKind::Operator(SLASH.to_string()), slash_spans[piece]));
			}
		}
		nodes
	}
}

/// The text of a text, or of the base of scripts if that is a text.
fn text_of(node: &Node) -> Option<&str> {
	match &node.kind {
		NodeKind::Text(text) => Some(text),
		NodeKind::Scripts { base, .. } => text_of(base).filter(|_| matches!(base.kind, NodeKind::Text(_))),
		_ => None,
	}
}

/// Where, in characters, `text` has a slash with a letter on each side, if it is one word.
fn slashes(text: &str) -> Vec<usize> {
	if text.contains(char::is_whitespace) {
		return Vec::new();
	}
	let chars: Vec<char> = text.chars().collect();
	(1..chars.len().saturating_sub(1))
		.filter(|&i| chars[i] == '/' && chars[i - 1].is_alphabetic() && chars[i + 1].is_alphabetic())
		.collect()
}

#[allow(clippy::cast_possible_truncation, reason = "a text is far shorter than 4 GB")]
fn char_index(i: usize) -> u32 {
	i as u32
}
