//! Reading back what a renderer wrote.
//!
//! Braille has fewer signs than print has meanings, and a reader settles
//! what is left by context. Where that goes wrong is hard to foresee case
//! by case, so a renderer can have its output read and compared instead.

use crate::{
	Limits, Options, Parsed, Rendered,
	bars::MAY_OPEN,
	diag::{Diagnostic, DiagnosticClass, DiagnosticCode},
	letters,
	symbols::{self as sym, OperatorClass, operator_class, prime_count, single_char},
	tree::{Node, NodeId, NodeKind},
};

/// Reads what was written with `parse`, and reports it if that does not
/// give `tree` again for certain. What is reported already is not reported
/// again.
pub(crate) fn read_back(
	tree: &Node,
	rendered: &mut Rendered,
	options: &Options,
	parse: impl Fn(&str, &Options) -> Parsed,
) {
	// What was written nests a little deeper than the tree: a base in
	// grouping indicators is one more thing to read.
	let depth = options.limits.max_depth.saturating_mul(2).saturating_add(2);
	let mut options = options.clone();
	options.limits = Limits { max_depth: depth, max_input_bytes: usize::MAX };
	options.ueb.input = Some(options.ueb.output);
	options.nemeth.input = Some(options.nemeth.output);
	let read = parse(&rendered.text, &options);
	let (mut wanted, mut got) = (Vec::new(), Vec::new());
	outline(tree, &mut wanted);
	outline(&read.tree, &mut got);
	if let Some(at) =
		(0..wanted.len().max(got.len())).find(|&i| wanted.get(i).map(|w| &w.0) != got.get(i).map(|g| &g.0))
	{
		if rendered.diagnostics.iter().any(|d| d.class() == DiagnosticClass::Ambiguous) {
			return;
		}
		let node = wanted.get(at).map_or(tree.id, |w| w.1);
		let diagnostic =
			Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, node, "this braille will be read as something else")
				.with_alternatives(&["what was meant"]);
		rendered.diagnostics.push(diagnostic);
		return;
	}
	// That a bar's partner may still come concerns only what is being typed.
	let matters = |d: &&Diagnostic| d.class() != DiagnosticClass::Incomplete && d.message != MAY_OPEN;
	for found in read.diagnostics.iter().filter(matters) {
		let at = found.span.map_or(0, |span| span.start);
		let node = rendered.segments.iter().find(|s| s.span.end > at).map_or(tree.id, |s| s.node);
		if rendered.diagnostics.iter().any(|d| d.class() == DiagnosticClass::Ambiguous && d.node == Some(node)) {
			continue;
		}
		let mut diagnostic = Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, node, found.message.clone());
		diagnostic.alternatives = found.alternatives.clone();
		rendered.diagnostics.push(diagnostic);
	}
}

/// A tree as a list of what is in it, leaving out the differences that
/// braille does not write and other diagnostics or the documentation cover.
fn outline(node: &Node, out: &mut Vec<(String, NodeId)>) {
	let head = match &node.kind {
		NodeKind::Row(_) => "row".to_string(),
		NodeKind::Number(text) => text.clone(),
		NodeKind::Identifier(text) => match single_char(text) {
			Some(letter) => letters::greek_spelling_variant(letter).to_string(),
			None => text.clone(),
		},
		NodeKind::Text(text) => {
			// A mark of punctuation after a word is the same whether the
			// tree has it as part of the text or on its own.
			let mut rest = text.as_str();
			while let Some(at) = rest.find(['.', ',', ';', ':', '?']) {
				if !rest[..at].trim().is_empty() {
					out.push((format!("text {}", rest[..at].trim()), node.id));
				}
				out.push((rest[at..=at].to_string(), node.id));
				out.push(("end".to_string(), node.id));
				let period = rest[at..].starts_with('.');
				rest = &rest[at + 1..];
				if period && rest.starts_with(' ') {
					// Two words of one text, and not two texts.
					out.push(("space".to_string(), node.id));
				}
			}
			if !rest.trim().is_empty() {
				out.push((format!("text {}", rest.trim()), node.id));
			}
			return;
		}
		NodeKind::Operator(op) => match operator_class(op) {
			OperatorClass::Invisible => return,
			OperatorClass::Ellipsis if op != sym::BLANK => sym::ELLIPSIS.to_string(),
			OperatorClass::Prime => {
				out.extend((0..prime_count(op)).map(|_| (sym::PRIME.to_string(), node.id)));
				return;
			}
			// Braille does not always show which of these print has.
			_ if sym::is_dash(op) => sym::DASH.to_string(),
			OperatorClass::OpenQuote if op == sym::OPEN_ANGLE_QUOTE => sym::OPEN_QUOTE.to_string(),
			OperatorClass::CloseQuote if op == sym::CLOSE_ANGLE_QUOTE => sym::CLOSE_QUOTE.to_string(),
			_ => sym::ordinary_length(op).to_string(),
		},
		NodeKind::Group { open, close, .. } => format!("group {open}{}", close.as_deref().unwrap_or("?")),
		NodeKind::Fraction { denominator, closed, .. } => format!("fraction {} {closed}", denominator.is_some()),
		NodeKind::Radical { index, closed, .. } => format!("radical {} {closed}", index.is_some()),
		NodeKind::Scripts { sub, sup, open, .. } => format!("scripts {} {} {open:?}", sub.is_some(), sup.is_some()),
		// Braille has no closing sign for one of these that could be missing.
		NodeKind::Modified { under, over, .. } => format!("modified {} {}", under.is_some(), over.is_some()),
		NodeKind::Unknown { text, .. } => format!("unknown {text}"),
	};
	out.push((head, node.id));
	node.children().iter().for_each(|(_, child)| outline(child, out));
	out.push(("end".to_string(), node.id));
}
