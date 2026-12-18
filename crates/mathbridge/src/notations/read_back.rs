//! Reading back what a renderer wrote.
//!
//! Braille has fewer signs than print has meanings, and a reader settles what is left by context. Where that goes wrong is hard to foresee case by case, so a renderer can have its output read and compared instead.

use crate::{
	Limits, Notation, Options, Parsed, Rendered,
	bars::MAY_OPEN,
	diag::{self, Diagnostic, DiagnosticClass, DiagnosticCode},
	letters,
	symbols::{self as sym, OperatorClass, operator_class, prime_count, single_char},
	tree::{Node, NodeId, NodeKind},
};

/// What to do where the braille is read as it was meant, but with a notice that it has another reading.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Notices {
	Report,
	Ignore,
}

/// Reads what was written with `parse`, and reports it if that does not give `tree` again for certain. What is reported already is not reported again.
pub(crate) fn read_back(
	tree: &Node,
	rendered: &mut Rendered,
	options: &Options,
	notices: Notices,
	parse: impl Fn(&str, &Options) -> Parsed,
) {
	// What was written in UEB nests a little deeper than the tree: a base in grouping indicators is one more thing to read. Nemeth has none.
	let depth = match rendered.notation {
		Notation::Ueb => options.limits.max_depth.saturating_mul(2).saturating_add(2),
		_ => options.limits.max_depth,
	};
	let mut options = options.clone();
	options.limits = Limits { max_depth: depth, max_input_bytes: usize::MAX };
	options.ueb.input = Some(options.ueb.output);
	options.nemeth.input = Some(options.nemeth.output);
	let read = parse(&rendered.text, &options);
	if rendered.notation == Notation::Nemeth && is_too_deep(&read) {
		return;
	}
	let (mut wanted, mut got) = (Vec::new(), Vec::new());
	if rendered.notation == Notation::Nemeth {
		outline(&as_printed(tree), rendered.notation, &mut wanted);
		outline(&as_printed(&read.tree), rendered.notation, &mut got);
	} else {
		outline(tree, rendered.notation, &mut wanted);
		outline(&read.tree, rendered.notation, &mut got);
	}
	if let Some(at) =
		(0..wanted.len().max(got.len())).find(|&i| wanted.get(i).map(|w| &w.0) != got.get(i).map(|g| &g.0))
	{
		if rendered.diagnostics.iter().any(|d| d.class() == DiagnosticClass::Ambiguous) {
			return;
		}
		let node = wanted.get(at).map_or(tree.id, |w| w.1);
		diag::push_capped(&mut rendered.diagnostics, read_otherwise(node, wanted.get(at), got.get(at)));
		return;
	}
	if notices == Notices::Ignore {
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
		diag::push_capped(&mut rendered.diagnostics, diagnostic);
	}
}

/// `tree` without what print does not show either, which Nemeth then has no way to write and no need to: that a script is on several items and not on the last of them (`{ab}^2`), and that a numeral is two side by side.
fn as_printed(tree: &Node) -> Node {
	let mut tree = tree.clone();
	settle_as_printed(&mut tree);
	tree
}

fn settle_as_printed(node: &mut Node) {
	match &mut node.kind {
		NodeKind::Row(items) => {
			let mut out: Vec<Node> = Vec::with_capacity(items.len());
			for mut item in items.drain(..) {
				settle_as_printed(&mut item);
				if let NodeKind::Scripts { base, .. } = &mut item.kind
					&& let NodeKind::Row(inner) = &mut base.kind
					&& let Some(last) = inner.pop()
				{
					let before = std::mem::take(inner);
					**base = last;
					before.into_iter().for_each(|item| push_as_printed(&mut out, item));
				}
				push_as_printed(&mut out, item);
			}
			*items = out;
		}
		NodeKind::Group { body, .. } => settle_as_printed(body),
		NodeKind::Fraction { numerator, denominator, .. } => {
			settle_as_printed(numerator);
			denominator.iter_mut().for_each(|part| settle_as_printed(part));
		}
		NodeKind::Radical { index, radicand, .. } => {
			index.iter_mut().for_each(|part| settle_as_printed(part));
			settle_as_printed(radicand);
		}
		NodeKind::Scripts { base, sub, sup, .. } => {
			settle_as_printed(base);
			sub.iter_mut().chain(sup).for_each(|part| settle_as_printed(part));
		}
		NodeKind::Modified { base, under, over, .. } => {
			settle_as_printed(base);
			under.iter_mut().chain(over).for_each(|part| settle_as_printed(part));
		}
		_ => {}
	}
}

/// Adds `item`, which a numeral before it joins if it begins with one.
fn push_as_printed(out: &mut Vec<Node>, mut item: Node) {
	let numeral = match &mut item.kind {
		NodeKind::Scripts { base, .. } => &mut base.kind,
		kind => kind,
	};
	if let NodeKind::Number(text) = numeral
		&& let Some(Node { kind: NodeKind::Number(before), .. }) = out.last()
	{
		text.insert_str(0, before);
		out.pop();
	}
	out.push(item);
}

/// Does the same for what was written in print, where a finished tree has to come back as it was. One with something still open does not, since most print is closed for the reader's sake.
pub(crate) fn read_back_print(
	tree: &Node,
	rendered: &mut Rendered,
	options: &Options,
	parse: impl Fn(&str, &Options) -> Parsed,
) {
	if !rendered.diagnostics.is_empty() || !is_finished(tree) {
		return;
	}
	let mut options = options.clone();
	options.limits.max_input_bytes = usize::MAX;
	let read = parse(&rendered.text, &options);
	if is_too_deep(&read) || read.tree.same_structure(tree) {
		return;
	}
	let (mut wanted, mut got) = (Vec::new(), Vec::new());
	outline(tree, rendered.notation, &mut wanted);
	outline(&read.tree, rendered.notation, &mut got);
	let at = (0..wanted.len()).find(|&i| got.get(i).map(|g| &g.0) != Some(&wanted[i].0));
	let node = at.map_or(tree.id, |at| wanted[at].1);
	diag::push_capped(
		&mut rendered.diagnostics,
		read_otherwise(node, at.and_then(|at| wanted.get(at)), at.and_then(|at| got.get(at))),
	);
}

/// True if what was written nests too deeply to be read at the caller's own limit, so that there is nothing to compare. Reading it at a higher one could take more of the stack than the caller allowed for.
fn is_too_deep(read: &Parsed) -> bool {
	read.diagnostics.iter().any(|d| d.code == DiagnosticCode::NestingTooDeep)
}

/// What is said where what was written will not be read as it was meant, and nothing names what it will be read as.
const READ_OTHERWISE: &str = "as written here, this will be read as something else";

/// The start of the same, where something does.
const READ_AS: &str = "as written here, this will be read as";

/// The report that what was written will be read otherwise, given the first entry of each outline that differs. It says what will be read and what was meant where both are something a person can name, and only that it will be read otherwise where they are not.
fn read_otherwise(node: NodeId, wanted: Option<&(String, NodeId)>, got: Option<&(String, NodeId)>) -> Diagnostic {
	let named = |entry: Option<&(String, NodeId)>| entry.and_then(|(head, _)| name_of(head));
	match (named(wanted), named(got)) {
		(Some(meant), Some(read)) if meant != read => Diagnostic::for_node(
			DiagnosticCode::AmbiguousSymbol,
			node,
			format!("{READ_AS} {read}, where {meant} was meant"),
		)
		.with_alternatives(&[meant.as_str()]),
		_ => Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, node, READ_OTHERWISE)
			.with_alternatives(&["what was meant"]),
	}
}

/// An entry of an outline in words, if it is something a person can name.
fn name_of(head: &str) -> Option<String> {
	let flag = |word: Option<&str>| word == Some("true");
	let mut words = head.split(' ');
	let first = words.next()?;
	Some(match first {
		"row" | "end" | "space" | "unknown" => return None,
		"text" => format!("the word \"{}\"", head.strip_prefix("text ")?),
		"group" => format!("the brackets \"{}\"", head.strip_prefix("group ")?.replace('?', "")),
		"fraction" => "a fraction".to_string(),
		"radical" if flag(words.next()) => "a root with an index".to_string(),
		"radical" => "a square root".to_string(),
		"scripts" | "modified" => {
			let (under, over) = (flag(words.next()), flag(words.next()));
			let (low, high) =
				if first == "scripts" { ("subscript", "superscript") } else { ("something under", "something over") };
			match (under, over) {
				(true, true) => format!("a {low} and a {high}"),
				(true, false) => format!("a {low}"),
				(false, true) => format!("a {high}"),
				(false, false) => return None,
			}
		}
		_ => match LOOKALIKES.iter().find(|(sign, _)| *sign == head) {
			Some((_, name)) => format!("{name} \"{head}\""),
			None => format!("\"{head}\""),
		},
	})
}

/// Names for signs that look and sound like others, and that braille may not tell apart.
const LOOKALIKES: &[(&str, &str)] = &[
	(":", "a colon"),
	(sym::RATIO, "a ratio sign"),
	(sym::SUM, "a summation sign"),
	("Σ", "the capital letter sigma"),
	(sym::PRODUCT, "a product sign"),
	("Π", "the capital letter pi"),
	(sym::MINUS, "a minus sign"),
	("-", "a hyphen"),
	("<", "a less-than sign"),
	(">", "a greater-than sign"),
	(sym::OPEN_ANGLE, "a left angle bracket"),
	(sym::CLOSE_ANGLE, "a right angle bracket"),
	(".", "a full stop"),
	(sym::BAR, "a vertical bar"),
	(sym::SUCH_THAT, "a single vertical bar"),
];

/// True if nothing in `tree` is still to be completed or was not understood.
fn is_finished(tree: &Node) -> bool {
	let mut finished = true;
	tree.walk(&mut |node| {
		finished &= match &node.kind {
			NodeKind::Group { close, .. } => close.is_some(),
			NodeKind::Fraction { denominator, closed, .. } => *closed && denominator.is_some(),
			NodeKind::Radical { closed, .. } => *closed,
			NodeKind::Scripts { open, .. } => open.is_none(),
			NodeKind::Modified { open, .. } => open.is_none(),
			NodeKind::Unknown { .. } => false,
			_ => true,
		};
	});
	finished
}

/// A tree as a list of what is in it, leaving out the differences that braille does not write and other diagnostics or the documentation cover.
fn outline(node: &Node, notation: Notation, out: &mut Vec<(String, NodeId)>) {
	let head = match &node.kind {
		NodeKind::Row(_) => "row".to_string(),
		NodeKind::Number(text) => text.clone(),
		NodeKind::Identifier(text) => match single_char(text) {
			Some(letter) => letters::greek_spelling_variant(letter).to_string(),
			None => text.clone(),
		},
		NodeKind::Text(text) => {
			// A mark of punctuation after a word is the same whether the tree has it as part of the text or on its own.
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
		// Nor has Nemeth a sign that closes a script.
		NodeKind::Scripts { sub, sup, .. } if notation == Notation::Nemeth => {
			format!("scripts {} {}", sub.is_some(), sup.is_some())
		}
		NodeKind::Scripts { sub, sup, open, .. } => format!("scripts {} {} {open:?}", sub.is_some(), sup.is_some()),
		// Braille has no closing sign for one of these that could be missing.
		NodeKind::Modified { under, over, .. } => format!("modified {} {}", under.is_some(), over.is_some()),
		NodeKind::Unknown { text, .. } => format!("unknown {text}"),
	};
	out.push((head, node.id));
	node.children().iter().for_each(|(_, child)| outline(child, notation, out));
	out.push(("end".to_string(), node.id));
}
