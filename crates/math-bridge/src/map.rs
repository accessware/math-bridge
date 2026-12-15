//! Source mapping: relating positions in one notation to positions in another.
//!
//! # Segments
//!
//! A parser cuts its whole input into [`Segment`]s, and a renderer cuts its
//! whole output the same way. Every byte belongs to exactly one segment, so
//! the segment list is also the lossless record of the text. Each segment says
//! which tree node it belongs to and which [`Part`] of that node it writes:
//! the node's own text, its opening or closing delimiter, the mark that
//! introduces one of its children, or something the notation needs but the
//! tree does not record ([`Part::Extra`]: whitespace, a numeric indicator, a
//! baseline indicator, an XML tag around a leaf).
//!
//! # Correspondence
//!
//! Two segments, one on each side, correspond when they write the same part
//! of the same node. That is the whole mapping; there is no arithmetic on
//! offsets. It follows that the mapping is not a function from integers to
//! integers:
//!
//! * A segment may have no counterpart. The Nemeth numeric indicator has none
//!   in LaTeX, and a LaTeX `{` has none in Nemeth.
//! * Order may differ. LaTeX allows `x^2_1`; Nemeth writes the subscript
//!   first.
//! * A boundary between two source segments can correspond to a stretch of
//!   target text, when the target has segments in between that the source
//!   lacks. [`Affinity`] chooses an end of that stretch.
//! * A position inside an indivisible symbol (`\alpha`, `⠨⠁`) has no exact
//!   image. It is moved to the nearer end and reported as
//!   [`MapKind::Interior`].
//!
//! [`SourceMap::to_target`] and [`SourceMap::to_source`] always return an
//! offset that is safe to slice at, together with a [`MapKind`] saying how
//! much to trust it.

use crate::{
	text::{Affinity, Span},
	tree::{NodeId, Slot},
};

/// The part of a node that a piece of text writes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
	/// The whole text of an indivisible leaf: an identifier, an operator, or
	/// unknown input.
	Atom,
	/// The `n`th character of a number or of text (counting from 0). Both map
	/// character by character.
	Char(u32),
	/// What opens the node: `(`, `\frac`, `⠹`, `<mfrac>`.
	Open,
	/// What closes the node: `)`, the last `}` of `\frac{}{}`, `⠼`, `</mfrac>`.
	Close,
	/// What introduces a child: the fraction line before a denominator, the
	/// `^` or level indicator before a superscript.
	Before(Slot),
	/// What ends a child, where the notation has such a thing.
	After(Slot),
	/// Text with no counterpart in other notations: whitespace, indicators
	/// that follow from context, markup around a leaf.
	Extra,
}

impl std::fmt::Display for Part {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Part::Atom => f.write_str("text"),
			Part::Char(n) => write!(f, "character {n}"),
			Part::Open => f.write_str("opening"),
			Part::Close => f.write_str("closing"),
			Part::Before(slot) => write!(f, "before {}", slot.name()),
			Part::After(slot) => write!(f, "after {}", slot.name()),
			Part::Extra => f.write_str("extra"),
		}
	}
}

/// A piece of text and the node part it writes. See the [module docs](self).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Segment {
	/// Where the text is.
	pub span: Span,
	/// The node it belongs to.
	pub node: NodeId,
	/// Which part of the node it writes.
	pub part: Part,
	/// A short name for what the text is in its own notation, for example
	/// `"numeric indicator"` or `"fraction line"`. For people; not stable.
	pub label: &'static str,
}

/// How a mapped offset was arrived at.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum MapKind {
	/// The position is an end of a segment that has a counterpart, and the
	/// result is the same end of that counterpart.
	Exact,
	/// The position was inside an indivisible segment. The result is the
	/// nearer end of its counterpart.
	Interior,
	/// The position touched only text with no counterpart. The result is the
	/// edge of the nearest text that has one, searching in the direction of
	/// the affinity first.
	Snapped,
	/// Nothing on this side corresponds to anything on the other side. The
	/// result is a safe default position.
	Unmapped,
}

/// The image of one offset in the other notation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MappedOffset {
	/// A UTF-8 byte offset in the other text, on a character boundary.
	pub offset: usize,
	/// How it was arrived at.
	pub kind: MapKind,
}

/// An offset given to a mapping function was past the end of its text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OffsetOutOfRange {
	/// The offset that was given.
	pub offset: usize,
	/// The length of the text it was meant for.
	pub len: usize,
}

impl std::fmt::Display for OffsetOutOfRange {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "offset {} is past the end of the text (length {})", self.offset, self.len)
	}
}

impl std::error::Error for OffsetOutOfRange {}

/// The correspondence between a source text and its translation.
#[derive(Clone, Debug)]
pub struct SourceMap {
	source: Vec<Segment>,
	target: Vec<Segment>,
	source_len: usize,
	target_len: usize,
	/// For each source segment, the index of its counterpart in `target`.
	to_target: Vec<Option<usize>>,
	/// For each target segment, the index of its counterpart in `source`.
	to_source: Vec<Option<usize>>,
}

impl SourceMap {
	/// Builds the map from the segments of a parse and of a rendering of the
	/// same tree. Both lists must be sorted and cover their text without gaps,
	/// which is what [`crate::Parsed::segments`] and
	/// [`crate::Rendered::segments`] guarantee.
	pub fn new(source: &[Segment], source_len: usize, target: &[Segment], target_len: usize) -> Self {
		use std::collections::HashMap;
		let mut by_key: HashMap<(NodeId, Part), usize> = HashMap::new();
		for (i, seg) in target.iter().enumerate() {
			if seg.part != Part::Extra {
				// If a renderer ever wrote the same part twice, the first wins.
				by_key.entry((seg.node, seg.part)).or_insert(i);
			}
		}
		let mut to_target = vec![None; source.len()];
		let mut to_source = vec![None; target.len()];
		for (i, seg) in source.iter().enumerate() {
			if seg.part == Part::Extra {
				continue;
			}
			if let Some(&j) = by_key.get(&(seg.node, seg.part))
				&& to_source[j].is_none()
			{
				to_target[i] = Some(j);
				to_source[j] = Some(i);
			}
		}
		SourceMap { source: source.to_vec(), target: target.to_vec(), source_len, target_len, to_target, to_source }
	}

	/// Maps a source offset to the target text.
	///
	/// The only error is an offset past the end. An offset that falls
	/// inside a character is treated as one inside an indivisible symbol:
	/// the result is still on a character boundary of the target, and its
	/// kind is not [`MapKind::Exact`].
	pub fn to_target(&self, offset: usize, affinity: Affinity) -> Result<MappedOffset, OffsetOutOfRange> {
		if offset > self.source_len {
			return Err(OffsetOutOfRange { offset, len: self.source_len });
		}
		Ok(map_offset(&self.source, &self.to_target, &self.target, offset, affinity))
	}

	/// Maps a target offset back to the source text. See
	/// [`to_target`](Self::to_target).
	pub fn to_source(&self, offset: usize, affinity: Affinity) -> Result<MappedOffset, OffsetOutOfRange> {
		if offset > self.target_len {
			return Err(OffsetOutOfRange { offset, len: self.target_len });
		}
		Ok(map_offset(&self.target, &self.to_source, &self.source, offset, affinity))
	}

	/// The target text that corresponds to a stretch of source text. The
	/// result can be empty (nothing in the stretch has a counterpart) or have
	/// several pieces (the target writes those parts in a different order or
	/// with other text in between). Pieces are sorted, and touching pieces are
	/// merged.
	pub fn target_spans(&self, source: Span) -> Vec<Span> {
		collect_spans(&self.source, &self.to_target, &self.target, source)
	}

	/// The source text that corresponds to a stretch of target text. See
	/// [`SourceMap::target_spans`].
	pub fn source_spans(&self, target: Span) -> Vec<Span> {
		collect_spans(&self.target, &self.to_source, &self.source, target)
	}

	/// Every source segment with its counterpart, in source order.
	pub fn source_segments(&self) -> impl Iterator<Item = (&Segment, Option<&Segment>)> {
		self.source.iter().zip(&self.to_target).map(|(s, t)| (s, t.map(|j| &self.target[j])))
	}

	/// Every target segment with its counterpart, in target order.
	pub fn target_segments(&self) -> impl Iterator<Item = (&Segment, Option<&Segment>)> {
		self.target.iter().zip(&self.to_source).map(|(t, s)| (t, s.map(|i| &self.source[i])))
	}
}

/// Index of the segment that contains the byte at `offset`, if any.
fn segment_starting_at_or_containing(segs: &[Segment], offset: usize) -> Option<usize> {
	let i = segs.partition_point(|s| s.span.end <= offset);
	(i < segs.len() && segs[i].span.start <= offset).then_some(i)
}

/// Index of the segment that contains the byte just before `offset`, if any.
fn segment_ending_at_or_containing(segs: &[Segment], offset: usize) -> Option<usize> {
	if offset == 0 {
		return None;
	}
	segment_starting_at_or_containing(segs, offset - 1)
}

pub(crate) fn map_offset(
	from: &[Segment],
	pairs: &[Option<usize>],
	to: &[Segment],
	offset: usize,
	affinity: Affinity,
) -> MappedOffset {
	let before = segment_ending_at_or_containing(from, offset);
	let after = segment_starting_at_or_containing(from, offset);
	let anchor = match affinity {
		Affinity::Before => before.or(after),
		Affinity::After => after.or(before),
	};
	let Some(i) = anchor else {
		return MappedOffset { offset: default_position(to), kind: MapKind::Unmapped };
	};
	// Which way to look for mapped text if the anchor itself has none. If the
	// preferred side had no segment at all (start or end of text), the anchor
	// came from the other side, and the search starts in that direction.
	let backward_first = match affinity {
		Affinity::Before => before.is_some(),
		Affinity::After => after.is_none(),
	};

	if let Some(j) = pairs[i] {
		let s = from[i].span;
		let t = to[j].span;
		if offset == s.start {
			return MappedOffset { offset: t.start, kind: MapKind::Exact };
		}
		if offset == s.end {
			return MappedOffset { offset: t.end, kind: MapKind::Exact };
		}
		let nearer_start = (offset - s.start) * 2 < s.len();
		return MappedOffset { offset: if nearer_start { t.start } else { t.end }, kind: MapKind::Interior };
	}

	// The anchor has no counterpart. Find the nearest text on each side
	// that has one.
	let backward = (0..i).rev().find(|&k| pairs[k].is_some());
	let forward = (i + 1..from.len()).find(|&k| pairs[k].is_some());
	// Text with no counterpart is still in a node, and in all that the node
	// is in: the tags around a MathML token, the braces of a LaTeX argument,
	// an indicator before a closing sign. If one of those nodes goes on to
	// the mapped text on one side, and stops short of the mapped text on the
	// other, the position stays in it, whatever the affinity. What is in a
	// node is all that is between the first and the last of its own text.
	let stays_back = encloses(&from[i..forward.unwrap_or(from.len())], backward.map_or(&[], |k| &from[..=k]), {
		forward.map_or(&[], |k| &from[k..])
	});
	let stays_ahead = encloses(&from[backward.map_or(0, |k| k + 1)..=i], forward.map_or(&[], |k| &from[k..]), {
		backward.map_or(&[], |k| &from[..=k])
	});
	let backward_first = match (stays_back, stays_ahead) {
		(true, false) => true,
		(false, true) => false,
		_ => backward_first,
	};
	// A mark that introduces a part has that part after it, and a mark that
	// ends one has it before. A position on the inner side of such a mark
	// is at the edge of the part, so it goes with the part: after the `_`
	// of `x^2_1` is the start of the subscript, wherever the other notation
	// writes it. A position within the mark goes the same way: in the
	// middle of `</mfrac>` is still in the fraction.
	let backward_first = match from[i].part {
		Part::Open | Part::Before(_) if offset > from[i].span.start => false,
		Part::Close | Part::After(_) if offset < from[i].span.end => true,
		_ => backward_first,
	};
	let backward = backward.and_then(|k| pairs[k]).map(|j| to[j].span.end);
	let forward = forward.and_then(|k| pairs[k]).map(|j| to[j].span.start);
	let found = if backward_first { backward.or(forward) } else { forward.or(backward) };
	match found {
		Some(offset) => MappedOffset { offset, kind: MapKind::Snapped },
		None => MappedOffset { offset: default_position(to), kind: MapKind::Unmapped },
	}
}

/// True if some node has text in `here` and in `inside`, and none in
/// `outside`.
fn encloses(here: &[Segment], inside: &[Segment], outside: &[Segment]) -> bool {
	let has = |segments: &[Segment], node| segments.iter().any(|s| s.node == node);
	// There are seldom more than one or two. If there is a long stretch of
	// text with no counterpart, its ends are enough to go by.
	let (near, far) = here.split_at(here.len().min(8));
	let far = &far[far.len().saturating_sub(8)..];
	let mut seen = None;
	near.iter().chain(far).any(|s| {
		let again = seen.replace(s.node) == Some(s.node);
		!again && has(inside, s.node) && !has(outside, s.node)
	})
}

/// Where to put a cursor when nothing corresponds: just inside the wrapper if
/// the text is wrapped (`<math>` ... `</math>`), otherwise at the start.
fn default_position(to: &[Segment]) -> usize {
	match (to.first(), to.last()) {
		(Some(first), Some(last)) if to.len() >= 2 && first.part == Part::Open && last.part == Part::Close => {
			first.span.end
		}
		_ => 0,
	}
}

fn collect_spans(from: &[Segment], pairs: &[Option<usize>], to: &[Segment], range: Span) -> Vec<Span> {
	let mut spans: Vec<Span> = from
		.iter()
		.zip(pairs)
		.filter(|(s, _)| s.span.intersects(range))
		.filter_map(|(_, p)| p.map(|j| to[j].span))
		.collect();
	spans.sort();
	let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
	for s in spans {
		match merged.last_mut() {
			Some(last) if last.end >= s.start => last.end = last.end.max(s.end),
			_ => merged.push(s),
		}
	}
	merged
}

/// Checks that `segments` are sorted, non-empty, do not overlap, and together
/// cover exactly `0..len`. Parsers and renderers uphold this; tests call it.
pub fn check_coverage(segments: &[Segment], len: usize) -> Result<(), String> {
	let mut at = 0;
	for seg in segments {
		if seg.span.start != at {
			return Err(format!("segment {} starts at {}, expected {at}", seg.label, seg.span.start));
		}
		if seg.span.is_empty() {
			return Err(format!("segment {} at {at} is empty", seg.label));
		}
		at = seg.span.end;
	}
	if at != len {
		return Err(format!("segments end at {at}, but the text has {len} bytes"));
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	fn seg(start: usize, end: usize, node: u32, part: Part) -> Segment {
		Segment { span: Span::new(start, end), node: NodeId(node), part, label: "test" }
	}

	/// Source `x^{2}+1`, target `x~2"+1` (one byte per cell, for readability).
	fn example() -> SourceMap {
		let source = [
			seg(0, 1, 1, Part::Atom),                      // x
			seg(1, 2, 2, Part::Before(Slot::Superscript)), // ^
			seg(2, 3, 2, Part::Extra),                     // {
			seg(3, 4, 3, Part::Char(0)),                   // 2
			seg(4, 5, 2, Part::After(Slot::Superscript)),  // }
			seg(5, 6, 4, Part::Atom),                      // +
			seg(6, 7, 5, Part::Char(0)),                   // 1
		];
		let target = [
			seg(0, 1, 1, Part::Atom),                      // x
			seg(1, 2, 2, Part::Before(Slot::Superscript)), // ~
			seg(2, 3, 3, Part::Char(0)),                   // 2
			seg(3, 4, 4, Part::Extra),                     // " (baseline indicator)
			seg(4, 5, 4, Part::Atom),                      // +
			seg(5, 6, 5, Part::Char(0)),                   // 1
		];
		check_coverage(&source, 7).unwrap();
		check_coverage(&target, 6).unwrap();
		SourceMap::new(&source, 7, &target, 6)
	}

	#[test]
	fn exact_positions() {
		let m = example();
		assert_eq!(m.to_target(0, Affinity::After).unwrap(), MappedOffset { offset: 0, kind: MapKind::Exact });
		assert_eq!(m.to_target(1, Affinity::Before).unwrap(), MappedOffset { offset: 1, kind: MapKind::Exact });
		assert_eq!(m.to_target(7, Affinity::Before).unwrap(), MappedOffset { offset: 6, kind: MapKind::Exact });
		assert_eq!(m.to_target(7, Affinity::After).unwrap(), MappedOffset { offset: 6, kind: MapKind::Exact });
	}

	#[test]
	fn a_boundary_can_map_to_a_stretch() {
		let m = example();
		// Between `}` and `+` in the source. In the target the baseline
		// indicator sits there, and affinity picks a side of it.
		let before = m.to_target(5, Affinity::Before).unwrap();
		let after = m.to_target(5, Affinity::After).unwrap();
		assert_eq!(before, MappedOffset { offset: 3, kind: MapKind::Snapped });
		assert_eq!(after, MappedOffset { offset: 4, kind: MapKind::Exact });
	}

	#[test]
	fn unmatched_text_snaps_to_its_neighbours() {
		let m = example();
		// Target offset 4 is after the baseline indicator, which has no
		// source counterpart. The indicator belongs to the plus sign, so a
		// cursor attached to it goes with the plus sign: after the brace
		// that ends the superscript, not inside it. What is typed there
		// lands on the baseline in both notations.
		assert_eq!(m.to_source(4, Affinity::Before).unwrap(), MappedOffset { offset: 5, kind: MapKind::Snapped });
		assert_eq!(m.to_source(4, Affinity::After).unwrap(), MappedOffset { offset: 5, kind: MapKind::Exact });
		// Before the indicator, a cursor attached to the `2` stays with it.
		assert_eq!(m.to_source(3, Affinity::Before).unwrap(), MappedOffset { offset: 4, kind: MapKind::Exact });
		assert_eq!(m.to_source(3, Affinity::After).unwrap(), MappedOffset { offset: 5, kind: MapKind::Snapped });
		// Inside the source's `{`, which belongs to the scripts node as the
		// `^` before it does.
		assert_eq!(m.to_target(3, Affinity::Before).unwrap(), MappedOffset { offset: 2, kind: MapKind::Snapped });
	}

	#[test]
	fn out_of_range_is_an_error_not_a_panic() {
		let m = example();
		assert_eq!(m.to_target(8, Affinity::Before), Err(OffsetOutOfRange { offset: 8, len: 7 }));
		assert_eq!(m.to_source(99, Affinity::After), Err(OffsetOutOfRange { offset: 99, len: 6 }));
	}

	#[test]
	fn interior_of_an_atom() {
		// `\alpha` (6 bytes) against a 2-byte target atom.
		let source = [seg(0, 6, 1, Part::Atom)];
		let target = [seg(0, 2, 1, Part::Atom)];
		let m = SourceMap::new(&source, 6, &target, 2);
		assert_eq!(m.to_target(2, Affinity::Before).unwrap(), MappedOffset { offset: 0, kind: MapKind::Interior });
		assert_eq!(m.to_target(4, Affinity::Before).unwrap(), MappedOffset { offset: 2, kind: MapKind::Interior });
		assert_eq!(m.to_source(1, Affinity::After).unwrap(), MappedOffset { offset: 6, kind: MapKind::Interior });
	}

	#[test]
	fn spans_follow_reordering() {
		// Source writes superscript then subscript; target the other way round.
		let source = [seg(0, 1, 1, Part::Atom), seg(1, 2, 2, Part::Atom), seg(2, 3, 3, Part::Atom)];
		let target = [seg(0, 1, 1, Part::Atom), seg(1, 2, 3, Part::Atom), seg(2, 3, 2, Part::Atom)];
		let m = SourceMap::new(&source, 3, &target, 3);
		assert_eq!(m.target_spans(Span::new(1, 2)), vec![Span::new(2, 3)]);
		assert_eq!(m.target_spans(Span::new(0, 2)), vec![Span::new(0, 1), Span::new(2, 3)]);
		assert_eq!(m.target_spans(Span::new(0, 3)), vec![Span::new(0, 3)]);
		assert_eq!(m.source_spans(Span::new(1, 2)), vec![Span::new(2, 3)]);
		assert!(m.target_spans(Span::empty(1)).is_empty());
	}

	#[test]
	fn empty_source_maps_inside_a_wrapper() {
		let target = [seg(0, 6, 0, Part::Open), seg(6, 13, 0, Part::Close)];
		let m = SourceMap::new(&[], 0, &target, 13);
		assert_eq!(m.to_target(0, Affinity::Before).unwrap(), MappedOffset { offset: 6, kind: MapKind::Unmapped });
		assert_eq!(m.to_source(3, Affinity::Before).unwrap(), MappedOffset { offset: 0, kind: MapKind::Unmapped });
	}

	#[test]
	fn coverage_check() {
		assert!(check_coverage(&[seg(0, 1, 0, Part::Atom), seg(2, 3, 0, Part::Atom)], 3).is_err());
		assert!(check_coverage(&[seg(0, 1, 0, Part::Atom)], 2).is_err());
		assert!(check_coverage(&[seg(0, 0, 0, Part::Atom)], 0).is_err());
		assert!(check_coverage(&[], 0).is_ok());
	}
}
