//! Invariants that hold for every input, however broken. Included by the
//! test files that need it with `#[path]`.

use std::collections::HashSet;

use math_bridge::{
	Affinity, Notation, Options, Parsed, Rendered, Translation, map::check_coverage, parse, tree::NodeId,
};

/// Parses `input` and checks everything that must be true of any parse.
pub fn checked_parse(input: &str, notation: Notation, options: &Options) -> Parsed {
	let parsed = parse(input, notation, options);
	let context = format!("{notation} input {input:?}");

	// The input is kept, and the segments account for every byte of it.
	assert_eq!(parsed.source, input, "{context}: the source was not kept");
	if let Err(problem) = check_coverage(&parsed.segments, input.len()) {
		panic!("{context}: segments do not cover the input: {problem}");
	}
	for segment in &parsed.segments {
		assert!(
			input.is_char_boundary(segment.span.start) && input.is_char_boundary(segment.span.end),
			"{context}: segment {segment:?} splits a character"
		);
	}

	// The tree is well formed and bounded.
	if let Err(problem) = parsed.tree.check_invariants() {
		panic!("{context}: {problem}\n{}", parsed.tree.pretty());
	}
	assert!(
		parsed.tree.depth() <= options.limits.max_tree_height(),
		"{context}: the tree is {} high, over the limit of {}",
		parsed.tree.depth(),
		options.limits.max_tree_height()
	);

	// Segments and diagnostics point at real nodes and real text.
	let ids = node_ids(&parsed);
	for segment in &parsed.segments {
		assert!(ids.contains(&segment.node), "{context}: segment {segment:?} names a node that is not in the tree");
	}
	for diagnostic in &parsed.diagnostics {
		if let Some(span) = diagnostic.span {
			assert!(span.start <= span.end && span.end <= input.len(), "{context}: {diagnostic:?} is out of range");
			assert!(
				input.is_char_boundary(span.start) && input.is_char_boundary(span.end),
				"{context}: {diagnostic:?} splits a character"
			);
		}
		if let Some(node) = diagnostic.node {
			assert!(ids.contains(&node), "{context}: {diagnostic:?} names a node that is not in the tree");
		}
		assert!(!diagnostic.message.is_empty(), "{context}: a diagnostic has no message");
	}
	parsed
}

fn node_ids(parsed: &Parsed) -> HashSet<NodeId> {
	let mut ids = HashSet::new();
	parsed.tree.walk(&mut |node| {
		ids.insert(node.id);
	});
	ids
}

/// Checks everything that must be true of any rendering of `parsed`.
pub fn check_rendered(parsed: &Parsed, rendered: &Rendered) {
	let context = format!("{} input {:?} written as {}", parsed.notation, parsed.source, rendered.notation);
	if let Err(problem) = check_coverage(&rendered.segments, rendered.text.len()) {
		panic!("{context}: segments do not cover the output {:?}: {problem}", rendered.text);
	}
	let ids = node_ids(parsed);
	for segment in &rendered.segments {
		assert!(ids.contains(&segment.node), "{context}: segment {segment:?} names a node that is not in the tree");
		assert!(
			rendered.text.is_char_boundary(segment.span.start) && rendered.text.is_char_boundary(segment.span.end),
			"{context}: segment {segment:?} splits a character"
		);
	}
	for diagnostic in &rendered.diagnostics {
		if let Some(node) = diagnostic.node {
			assert!(ids.contains(&node), "{context}: {diagnostic:?} names a node that is not in the tree");
		}
	}
}

/// Checks that every position maps somewhere safe in both directions.
pub fn check_map(t: &Translation) {
	let source = &t.parsed.source;
	let target = &t.rendered.text;
	let context = format!("{} input {source:?} mapped to {} {target:?}", t.parsed.notation, t.rendered.notation);
	for affinity in [Affinity::Before, Affinity::After] {
		for offset in (0..=source.len()).filter(|&o| source.is_char_boundary(o)) {
			let mapped = t.to_target(offset, affinity).unwrap_or_else(|e| panic!("{context}: {e}"));
			assert!(
				mapped.offset <= target.len() && target.is_char_boundary(mapped.offset),
				"{context}: source offset {offset} mapped to {mapped:?}, which is not a position in the target"
			);
		}
		for offset in (0..=target.len()).filter(|&o| target.is_char_boundary(o)) {
			let mapped = t.to_source(offset, affinity).unwrap_or_else(|e| panic!("{context}: {e}"));
			assert!(
				mapped.offset <= source.len() && source.is_char_boundary(mapped.offset),
				"{context}: target offset {offset} mapped to {mapped:?}, which is not a position in the source"
			);
		}
		assert!(t.to_target(source.len() + 1, affinity).is_err(), "{context}: an offset past the end was accepted");
		assert!(t.to_source(target.len() + 1, affinity).is_err(), "{context}: an offset past the end was accepted");
	}
}

/// Parses `input` as `from`, writes it in every notation, and checks all of
/// the invariants along the way. What is written must itself be readable
/// in its own notation.
pub fn check_everything(input: &str, from: Notation, options: &Options) {
	let parsed = checked_parse(input, from, options);
	for to in Notation::ALL {
		let rendered = parsed.render(to, options);
		check_rendered(&parsed, &rendered);
		let map = parsed.map_to(&rendered);
		let translation = Translation { parsed: parsed.clone(), rendered, map };
		check_map(&translation);
		checked_parse(&translation.rendered.text, to, options);
	}
}
