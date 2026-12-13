//! MathML to tree.
//!
//! Recursive descent over the tokens from [`xml::tokenize`]. MathML nests
//! explicitly, so the tree mostly falls out of the element structure. Two
//! things do not:
//!
//! * `<mrow>` has no printed form. Its children join the row they are in,
//!   unless the `<mrow>` is an argument (a numerator, a script, ...), where
//!   it marks the argument's extent.
//! * MathML has no element for a parenthesised group. Delimiters are plain
//!   `<mo>` elements, and [`Parser::pair_delimiters`] pairs them within each
//!   row so that the tree matches what the other notations produce.
//!
//! Markup that is broken or cut off never stops the parser: an element with
//! no end tag is closed where its parent ends or where the input does, and
//! is reported.

use std::collections::{HashMap, HashSet};

use super::xml::{self, Token};
use crate::{
	Notation, Options, Parsed,
	bars::{bar_sign, could_pair_otherwise, ends_operand, may_open, settle, settle_colons},
	diag::{Diagnostic, DiagnosticCode},
	map::Part,
	modified::{Modifiers, modify},
	quotes::settle_quotes,
	sink::Sink,
	symbols::{
		BLANK, DOUBLE_BAR, MACRON, OperatorClass, PARALLEL, PERCENT, QUESTION, canonical_operator, is_close_delimiter,
		is_function_name, is_open_delimiter, is_sign_identifier, operator_class,
	},
	text::Span,
	tree::{Node, NodeId, NodeKind},
	words::tidy,
};

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let mut sink = Sink::new(input, Notation::MathMl, &options.limits);
	let root_id = sink.fresh();
	let mut parser = Parser {
		text: input,
		tokens: xml::tokenize(input),
		pos: 0,
		sink,
		open: Vec::new(),
		delimiters: HashMap::new(),
		single_bars: Vec::new(),
	};
	let (arguments, _) = parser.children(root_id, 0);
	let items = arguments.into_iter().flat_map(|a| a.items).collect();
	let items = parser.pair_delimiters(items, 0, false);
	let mut root = parser.sink.node_with(root_id, NodeKind::Row(items), Span::new(0, input.len()));
	let mut doubtful = Vec::new();
	settle(&mut root, false, &mut doubtful, &|id| parser.sink.span(id));
	settle_colons(&mut root, false, &HashSet::new(), &mut doubtful, &|id| parser.sink.span(id));
	doubtful.into_iter().for_each(|diagnostic| parser.sink.diag_full(diagnostic));
	settle_quotes(&mut root, &mut parser.sink);
	parser.report_unpaired(&root);
	parser.sink.finish(root)
}

/// What one child element contributes: usually one node, several for an
/// `<mrow>`, none for an empty token element.
struct Argument {
	items: Vec<Node>,
	span: Span,
	/// It is the `<mprescripts/>` of an `<mmultiscripts>`.
	divides: bool,
}

/// How the children of an element ended.
#[derive(Clone, Copy)]
enum End {
	/// With the element's own end tag.
	Tag(Span),
	/// With the end of the input.
	Input,
	/// With the end tag of an enclosing element.
	Implied,
}

/// MathML elements this crate recognises but does not handle.
const UNSUPPORTED: &[&str] = &[
	"mspace",
	"ms",
	"mglyph",
	"mfenced",
	"menclose",
	"mstyle",
	"merror",
	"mpadded",
	"mphantom",
	"mprescripts",
	"none",
	"mtable",
	"mtr",
	"mlabeledtr",
	"mtd",
	"maction",
	"semantics",
	"annotation",
	"annotation-xml",
];

/// Where the sink keeps the segments of one `<mo>` element, so that they
/// can be revised if the element turns out to be a delimiter of a group.
struct TokenSegments {
	/// All of the element's segments, as positions in the sink.
	all: std::ops::Range<usize>,
	/// The segment holding the element's text.
	text: usize,
}

struct Parser<'a> {
	text: &'a str,
	tokens: Vec<(Token<'a>, Span)>,
	pos: usize,
	sink: Sink<'a>,
	/// The names of the elements that are open, outermost first.
	open: Vec<&'a str>,
	/// For each `<mo>` holding a delimiter, where its text is.
	delimiters: HashMap<NodeId, TokenSegments>,
	/// The bars written `|` that found no partner in their own row.
	single_bars: Vec<NodeId>,
}

impl<'a> Parser<'a> {
	/// The offset of the token about to be read.
	fn offset(&self) -> usize {
		self.tokens.get(self.pos).map_or(self.text.len(), |t| t.1.start)
	}

	fn unknown(&mut self, span: Span, code: DiagnosticCode, message: String) -> Argument {
		let text = self.text[span.start..span.end].to_string();
		let node = self.sink.node(NodeKind::Unknown { notation: Notation::MathMl, text }, span);
		self.sink.seg(span, node.id, Part::Atom, "unrecognized");
		self.sink.diag_full(Diagnostic::new(code, span, message).with_node(node.id));
		Argument { items: vec![node], span, divides: false }
	}

	/// Reads child elements until the end tag of the innermost open element,
	/// the end tag of one further out, or the end of the input. Text between
	/// them is attributed to `owner`.
	fn children(&mut self, owner: NodeId, depth: usize) -> (Vec<Argument>, End) {
		let mut arguments = Vec::new();
		loop {
			let Some(&(token, span)) = self.tokens.get(self.pos) else { return (arguments, End::Input) };
			match token {
				Token::Text(text) => {
					self.pos += 1;
					if text.trim().is_empty() {
						self.sink.seg(span, owner, Part::Extra, "white space");
					} else {
						let message = "text must be inside a token element such as <mi>, <mn>, or <mo>".to_string();
						arguments.push(self.unknown(span, DiagnosticCode::UnexpectedToken, message));
					}
				}
				Token::Ignorable => {
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "comment");
				}
				Token::CData => {
					self.pos += 1;
					let message = "a CDATA section is not supported".to_string();
					arguments.push(self.unknown(span, DiagnosticCode::UnsupportedConstruct, message));
				}
				Token::Partial => {
					self.pos += 1;
					let message = "this markup is cut off by the end of the input".to_string();
					arguments.push(self.unknown(span, DiagnosticCode::PartialToken, message));
				}
				Token::Stray => {
					self.pos += 1;
					let message = "this is not a complete tag; a `<` in text is written &lt;".to_string();
					arguments.push(self.unknown(span, DiagnosticCode::Syntax, message));
				}
				Token::End { name } => {
					if self.open.last() == Some(&name) {
						self.pos += 1;
						return (arguments, End::Tag(span));
					}
					if self.open.contains(&name) {
						return (arguments, End::Implied);
					}
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "end tag");
					self.sink.diag(DiagnosticCode::Syntax, span, format!("</{name}> matches no open element"));
				}
				Token::Start { .. } => arguments.push(self.element(owner, depth)),
			}
		}
	}

	/// Reads the children of the element whose start tag was just consumed.
	fn children_of(
		&mut self,
		name: &'a str,
		self_closing: bool,
		start: Span,
		owner: NodeId,
		depth: usize,
	) -> (Vec<Argument>, End) {
		if self_closing {
			return (Vec::new(), End::Tag(Span::empty(start.end)));
		}
		self.open.push(name);
		let result = self.children(owner, depth + 1);
		self.open.pop();
		result
	}

	/// Records how an element ended and returns whether it counts as closed.
	/// `report` is false for elements whose tree node has its own way of
	/// saying it was left open.
	fn end(&mut self, end: End, id: NodeId, part: Part, start: Span, name: &str, report: bool) -> bool {
		match end {
			End::Tag(span) => {
				self.sink.seg(span, id, part, "end tag");
				true
			}
			End::Input => {
				if report {
					self.sink.diag(DiagnosticCode::UnclosedDelimiter, start, format!("<{name}> is not closed"));
				}
				false
			}
			End::Implied => {
				self.sink.diag(DiagnosticCode::Syntax, start, format!("<{name}> has no end tag of its own"));
				true
			}
		}
	}

	/// Reads the element whose start tag is the current token.
	fn element(&mut self, owner: NodeId, depth: usize) -> Argument {
		let Some(&(Token::Start { name, attributes, self_closing }, start)) = self.tokens.get(self.pos) else {
			// Only called at a start tag.
			return Argument { items: Vec::new(), span: Span::empty(self.offset()), divides: false };
		};
		let local = xml::local_name(name);
		match local {
			"math" | "mrow" => {
				if depth >= self.sink.max_depth() {
					return self.skip_element(
						DiagnosticCode::NestingTooDeep,
						"this is nested too deeply to be read".to_string(),
					);
				}
				self.pos += 1;
				// `<math>` wraps the whole expression; `<mrow>` is invisible.
				let (open, close) =
					if local == "math" { (Part::Open, Part::Close) } else { (Part::Extra, Part::Extra) };
				self.sink.seg(start, owner, open, "start tag");
				let (arguments, end) = self.children_of(name, self_closing, start, owner, depth);
				self.end(end, owner, close, start, name, true);
				let items = arguments.into_iter().flat_map(|a| a.items).collect();
				let items = self.pair_delimiters(items, depth, local == "mrow");
				Argument { items, span: Span::new(start.start, self.offset()), divides: false }
			}
			"mn" | "mi" | "mo" | "mtext" => self.token_element(local, name, attributes, self_closing, start, owner),
			"mfrac" | "msqrt" | "mroot" | "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" => {
				if depth >= self.sink.max_depth() {
					return self.skip_element(
						DiagnosticCode::NestingTooDeep,
						"this is nested too deeply to be read".to_string(),
					);
				}
				if local == "mfrac" {
					// Without its line, or with a slanted one, `<mfrac>` is
					// different notation.
					let no_line = xml::attribute(attributes, "linethickness").is_some_and(is_zero_length);
					let bevelled = xml::attribute(attributes, "bevelled").is_some_and(|v| v.trim() == "true");
					if no_line || bevelled {
						let message = "an <mfrac> without a horizontal line is not supported".to_string();
						return self.skip_element(DiagnosticCode::UnsupportedConstruct, message);
					}
				}
				self.pos += 1;
				let from = self.sink.mark();
				let id = self.sink.fresh();
				self.sink.seg(start, id, Part::Open, "start tag");
				let (arguments, end) = self.children_of(name, self_closing, start, id, depth);
				let has_flag = matches!(local, "mfrac" | "msqrt" | "mroot");
				let closed = self.end(end, id, Part::Close, start, name, !has_flag);
				let span = Span::new(start.start, self.offset());
				let node = self.layout(local, from, id, arguments, closed, start, span, depth);
				Argument { items: vec![node], span, divides: false }
			}
			"none" | "mprescripts" if self.open.last().is_some_and(|open| xml::local_name(open) == "mmultiscripts") => {
				self.pos += 1;
				self.sink.seg(start, owner, Part::Extra, "start tag");
				let (arguments, end) = self.children_of(name, self_closing, start, owner, depth);
				self.end(end, owner, Part::Extra, start, name, true);
				let items = arguments.into_iter().flat_map(|a| a.items).collect();
				Argument { items, span: Span::new(start.start, self.offset()), divides: local == "mprescripts" }
			}
			"mmultiscripts" => {
				if depth >= self.sink.max_depth() {
					return self.skip_element(
						DiagnosticCode::NestingTooDeep,
						"this is nested too deeply to be read".to_string(),
					);
				}
				self.pos += 1;
				let from = self.sink.mark();
				let id = self.sink.fresh();
				self.sink.seg(start, id, Part::Open, "start tag");
				let (arguments, end) = self.children_of(name, self_closing, start, id, depth);
				self.end(end, id, Part::Close, start, name, true);
				let span = Span::new(start.start, self.offset());
				let items = self.multiscripts(from, id, owner, arguments, start, span, depth);
				Argument { items, span, divides: false }
			}
			_ if UNSUPPORTED.contains(&local) => self
				.skip_element(DiagnosticCode::UnsupportedConstruct, format!("the element <{name}> is not supported")),
			_ => {
				self.skip_element(DiagnosticCode::UnknownName, format!("<{name}> is not a Presentation MathML element"))
			}
		}
	}

	/// Builds the items of an `<mmultiscripts>` from its children: the base
	/// with the scripts on its right, and before it those on its left.
	#[allow(clippy::too_many_arguments)]
	fn multiscripts(
		&mut self,
		from: usize,
		id: NodeId,
		owner: NodeId,
		arguments: Vec<Argument>,
		start: Span,
		span: Span,
		depth: usize,
	) -> Vec<Node> {
		let end = span.end;
		let mut arguments = arguments.into_iter().peekable();
		let base = arguments.next_if(|argument| !argument.divides);
		let mut sides: [Vec<Argument>; 2] = [Vec::new(), Vec::new()];
		let mut side = 0;
		for argument in arguments {
			if argument.divides && side == 0 {
				side = 1;
			} else {
				sides[side].push(argument);
			}
		}
		let has_base = base.is_some();
		if !has_base || sides.iter().any(|side| side.len() % 2 != 0) {
			let message = "<mmultiscripts> takes a base, and then pairs of a subscript and a superscript";
			self.sink.diag(DiagnosticCode::WrongArity, start, message.to_string());
		}
		let [right, left] = sides;
		// The tags belong to the first node there is.
		let mut free = Some(id);
		let mut base = base.map_or(Vec::new(), |base| base.items);
		for (sub, sup) in self.script_pairs(right) {
			let inner = match base.len() {
				1 => base.remove(0),
				_ => {
					let at = base.first().map_or(Span::empty(start.end.min(end)), |first| self.sink.span(first.id));
					let end = self.content_end(&base, at.end);
					self.sink.node(NodeKind::Row(base), Span::new(at.start, end.max(at.start)))
				}
			};
			let id = free.take().unwrap_or_else(|| self.sink.fresh());
			let kind = NodeKind::Scripts { base: Box::new(inner), sub, sup, open: None };
			let node = self.sink.node_with(id, kind, span);
			base = vec![self.sink.item(node, depth)];
		}
		let mut items = Vec::new();
		for (sub, sup) in self.script_pairs(left) {
			let empty = Box::new(self.sink.empty_row(start.end.min(end)));
			let id = free.take().unwrap_or_else(|| self.sink.fresh());
			let kind = NodeKind::Scripts { base: empty, sub, sup, open: None };
			items.push(self.sink.node_with(id, kind, span));
		}
		if free.is_some() {
			self.sink.reassign(from, id, owner);
		}
		items.append(&mut base);
		items
	}

	/// Pairs of a subscript and a superscript. One that is empty is not there.
	#[allow(clippy::type_complexity)]
	fn script_pairs(&mut self, scripts: Vec<Argument>) -> Vec<(Option<Box<Node>>, Option<Box<Node>>)> {
		let mut rows = scripts.into_iter().map(|argument| {
			let Argument { items, span, .. } = argument;
			(!items.is_empty()).then(|| Box::new(self.sink.node(NodeKind::Row(items), span)))
		});
		let mut pairs = Vec::new();
		while let Some(sub) = rows.next() {
			let sup = rows.next().flatten();
			if sub.is_some() || sup.is_some() {
				pairs.push((sub, sup));
			}
		}
		pairs
	}

	/// Builds the node of a layout element from its children.
	#[allow(clippy::too_many_arguments)]
	fn layout(
		&mut self,
		local: &str,
		from: usize,
		id: NodeId,
		mut arguments: Vec<Argument>,
		closed: bool,
		start: Span,
		span: Span,
		depth: usize,
	) -> Node {
		// The inside of the element, for placing rows that have no content.
		let inside = start.end.min(span.end);

		if local == "msqrt" {
			// The children of `<msqrt>` form one row.
			let items = arguments.into_iter().flat_map(|a| a.items).collect();
			let items = self.pair_delimiters(items, depth, false);
			let content = Span::new(inside, self.content_end(&items, inside));
			let radicand = self.sink.node(NodeKind::Row(items), content);
			return self.sink.node_with(
				id,
				NodeKind::Radical { index: None, radicand: Box::new(radicand), closed },
				span,
			);
		}

		let wanted = if matches!(local, "msubsup" | "munderover") { 3 } else { 2 };
		if arguments.len() > wanted {
			self.sink.diag(
				DiagnosticCode::WrongArity,
				start,
				format!("<{local}> takes {wanted} children; the extra ones were read as part of the last"),
			);
			let extra: Vec<Argument> = arguments.drain(wanted..).collect();
			if let Some(last) = arguments.last_mut() {
				for argument in extra {
					last.span.end = last.span.end.max(argument.span.end);
					last.items.extend(argument.items);
				}
			}
		} else if arguments.len() < wanted && closed {
			let found = arguments.len();
			self.sink.diag(
				DiagnosticCode::WrongArity,
				start,
				format!("<{local}> takes {wanted} children, and this one has {found}"),
			);
		}

		let mut arguments = arguments.into_iter();
		let first = arguments.next();
		let mut rows: Vec<Option<Node>> = Vec::new();
		for argument in arguments {
			rows.push(Some(self.sink.node(NodeKind::Row(argument.items), argument.span)));
		}
		rows.resize_with(2, || None);
		let end = span.end;
		let second = rows[0].take();
		let third = rows[1].take();

		let kind = match local {
			"mfrac" => {
				let numerator = match first {
					Some(a) => self.sink.node(NodeKind::Row(a.items), a.span),
					None => self.sink.empty_row(inside),
				};
				let closed = closed && second.is_some();
				NodeKind::Fraction { numerator: Box::new(numerator), denominator: second.map(Box::new), closed }
			}
			"mroot" => {
				let radicand = match first {
					Some(a) => self.sink.node(NodeKind::Row(a.items), a.span),
					None => self.sink.empty_row(inside),
				};
				// `<mroot>` always has an index; one that is missing is empty.
				let index = match second {
					Some(index) => index,
					None => self.sink.empty_row(end),
				};
				NodeKind::Radical { index: Some(Box::new(index)), radicand: Box::new(radicand), closed }
			}
			_ => {
				let base = match first {
					Some(mut a) if a.items.len() == 1 => a.items.remove(0),
					Some(a) => self.sink.node(NodeKind::Row(a.items), a.span),
					None => self.sink.empty_row(inside),
				};
				let script = |row: Option<Node>, sink: &mut Sink<'a>| match row {
					Some(row) => row,
					None => sink.empty_row(end),
				};
				let (sub, sup) = match local {
					"munder" | "mover" | "munderover" => {
						let second = Some(line(script(second, &mut self.sink)));
						let (under, over) = match local {
							"munder" => (second, None),
							"mover" => (None, second),
							_ => (second, Some(line(script(third, &mut self.sink)))),
						};
						return modify(&mut self.sink, from, id, base, Modifiers { under, over, open: None }, span);
					}
					"msub" => (Some(script(second, &mut self.sink)), None),
					"msup" => (None, Some(script(second, &mut self.sink))),
					_ => (Some(script(second, &mut self.sink)), Some(script(third, &mut self.sink))),
				};
				NodeKind::Scripts { base: Box::new(base), sub: sub.map(Box::new), sup: sup.map(Box::new), open: None }
			}
		};
		self.sink.node_with(id, kind, span)
	}

	fn content_end(&self, items: &[Node], otherwise: usize) -> usize {
		items.last().map_or(otherwise, |n| self.sink.span(n.id).end)
	}

	/// `<mn>`, `<mi>`, or `<mo>`: an element whose content is text.
	fn token_element(
		&mut self,
		local: &str,
		name: &'a str,
		attributes: &str,
		self_closing: bool,
		start: Span,
		owner: NodeId,
	) -> Argument {
		self.pos += 1;
		let first = self.sink.mark();
		let id = self.sink.fresh();
		self.sink.seg(start, id, Part::Extra, "start tag");
		let mut texts: Vec<Span> = Vec::new();
		if !self_closing {
			loop {
				let Some(&(token, span)) = self.tokens.get(self.pos) else {
					self.sink.diag(DiagnosticCode::UnclosedDelimiter, start, format!("<{name}> is not closed"));
					break;
				};
				match token {
					Token::Text(_) => {
						self.pos += 1;
						texts.push(span);
					}
					Token::Ignorable => {
						self.pos += 1;
						self.sink.seg(span, id, Part::Extra, "comment");
					}
					Token::End { name: end } if end == name => {
						self.pos += 1;
						self.sink.seg(span, id, Part::Extra, "end tag");
						break;
					}
					Token::End { name: end } if self.open.contains(&end) => {
						self.sink.diag(DiagnosticCode::Syntax, start, format!("<{name}> has no end tag of its own"));
						break;
					}
					Token::Start { .. } => {
						let skipped = self.skip_span();
						self.sink.seg(skipped, id, Part::Extra, "markup");
						self.sink.diag(
							DiagnosticCode::UnsupportedConstruct,
							skipped,
							format!("markup inside <{name}> is not supported and was passed over"),
						);
					}
					Token::CData => {
						self.pos += 1;
						self.sink.seg(span, id, Part::Extra, "markup");
						self.sink.diag(
							DiagnosticCode::UnsupportedConstruct,
							span,
							format!("a CDATA section inside <{name}> is not supported and was passed over"),
						);
					}
					Token::End { .. } | Token::Stray => {
						self.pos += 1;
						self.sink.seg(span, id, Part::Extra, "markup");
						self.sink.diag(DiagnosticCode::Syntax, span, "this does not belong here and was passed over");
					}
					Token::Partial => {
						self.pos += 1;
						self.sink.seg(span, id, Part::Extra, "markup");
						self.sink.diag(
							DiagnosticCode::PartialToken,
							span,
							"this markup is cut off by the end of the input",
						);
					}
				}
			}
		}
		let whole = Span::new(start.start, self.offset());

		// The content is the text with references decoded and the white
		// space around it removed (MathML 3, section 2.1.7).
		let raw: String = texts.iter().map(|s| &self.text[s.start..s.end]).collect();
		let (decoded, unknown) = super::decode(&raw);
		for reference in unknown {
			let at = texts.first().copied().unwrap_or(start);
			self.sink.diag(
				DiagnosticCode::UnknownName,
				at,
				format!("the character reference {reference} is not known and was kept as written"),
			);
		}
		let content = decoded.trim();

		let simple = texts.len() == 1 && !raw.contains('&');
		let mut text_segment = None;
		for (k, span) in texts.iter().enumerate() {
			let text = &self.text[span.start..span.end];
			let lead = text.len() - text.trim_start().len();
			let core = Span::new(span.start + lead, span.start + text.trim_end().len().max(lead));
			self.sink.seg(Span::new(span.start, core.start), id, Part::Extra, "white space");
			if k > 0 || core.is_empty() {
				self.sink.seg(core, id, Part::Extra, "text");
			} else if local == "mn" && simple {
				for (i, (offset, c)) in self.text[core.start..core.end].char_indices().enumerate() {
					let at = core.start + offset;
					self.sink.seg(Span::new(at, at + c.len_utf8()), id, Part::Char(i as u32), "digit");
				}
			} else if local == "mtext" && simple {
				self.sink.text_segs(core, id, 0, "text");
			} else if local == "mn" || local == "mtext" {
				self.sink.seg(core, id, Part::Char(0), "digits");
			} else {
				text_segment = Some(self.sink.mark());
				self.sink.seg(core, id, Part::Atom, "text");
			}
			self.sink.seg(Span::new(core.end, span.end), id, Part::Extra, "white space");
		}

		let all = first..self.sink.mark();
		if content.is_empty() {
			// An empty token element is a placeholder: nothing is there yet.
			// It makes no node, so its markup belongs to what it is in.
			self.sink.give(all, owner, true);
			return Argument { items: Vec::new(), span: whole, divides: false };
		}
		if let ("mo", Some(text)) = (local, text_segment) {
			self.delimiters.insert(id, TokenSegments { all, text });
		}
		let kind = match local {
			"mn" => NodeKind::Number(content.to_string()),
			"mi" => {
				if xml::attribute(attributes, "mathvariant").is_some_and(|v| !matches!(v.trim(), "italic" | "normal")) {
					self.sink.diag(
						DiagnosticCode::UnsupportedConstruct,
						start,
						"the mathvariant attribute is not supported; the letter was read as plain",
					);
				}
				// MathJax writes `∀`, `∃`, and `¬` as identifiers.
				let sign = canonical_operator(content);
				let left_out = sign == BLANK || sign == QUESTION;
				if operator_class(sign) == OperatorClass::Prefix || left_out || sign == PERCENT {
					NodeKind::Operator(sign.to_string())
				} else if is_sign_identifier(sign) {
					NodeKind::Identifier(sign.to_string())
				} else {
					NodeKind::Identifier(content.to_string())
				}
			}
			"mtext" => NodeKind::Text(tidy(content)),
			// The empty set, infinity, and the like are identifiers, whatever
			// element they are in, and so is a name such as `lim`, which MathJax
			// writes as an operator.
			_ if is_sign_identifier(canonical_operator(content)) || is_function_name(content) => {
				NodeKind::Identifier(canonical_operator(content).to_string())
			}
			_ => NodeKind::Operator(canonical_operator(content).to_string()),
		};
		let node = self.sink.node_with(id, kind, whole);
		Argument { items: vec![node], span: whole, divides: false }
	}

	/// Passes over the element whose start tag is the current token and
	/// returns the text it covers. Tags are counted, not matched by name.
	fn skip_span(&mut self) -> Span {
		let start = self.offset();
		let mut open = 0usize;
		while let Some(&(token, _)) = self.tokens.get(self.pos) {
			self.pos += 1;
			match token {
				Token::Start { self_closing: false, .. } => open += 1,
				Token::End { .. } => open = open.saturating_sub(1),
				_ => {}
			}
			if open == 0 {
				break;
			}
		}
		Span::new(start, self.offset())
	}

	/// Keeps the element whose start tag is the current token as an unknown
	/// node.
	fn skip_element(&mut self, code: DiagnosticCode, message: String) -> Argument {
		let span = self.skip_span();
		self.unknown(span, code, message)
	}

	/// Pairs the delimiters among `items` into groups. A right delimiter
	/// closes the nearest left delimiter before it, whatever their shapes
	/// (`[0, 1)` is legitimate). A left delimiter with no partner becomes a
	/// group that is not closed; a right delimiter with none stays an
	/// operator, and so does a single vertical bar.
	///
	/// Converters from TeX often attach a script to the closing delimiter
	/// alone, as in `<msup><mo>)</mo><mn>2</mn></msup>`. That closes the
	/// group too, and the script moves to the group, which is what it is
	/// printed against.
	///
	/// Vertical bars are paired as `bars` describes, except that a bar at
	/// the end of a row closes whatever it can. One that is left over in an
	/// `<mrow>` (`in_mrow`) may belong with one in the row around it, so it
	/// stays an operator unless it begins the `<mrow>`.
	fn pair_delimiters(&mut self, mut items: Vec<Node>, depth: usize, in_mrow: bool) -> Vec<Node> {
		parallels_as_bars(&mut items);
		let is_open = |n: &Node| matches!(&n.kind, NodeKind::Operator(op) if is_open_delimiter(op));
		let is_close = |n: &Node| matches!(&n.kind, NodeKind::Operator(op) if is_close_delimiter(op));
		if !items.iter().any(|n| is_open(n) || bar_sign(n).is_some()) {
			return items;
		}

		let count = items.len();
		let mut out: Vec<Node> = Vec::with_capacity(count);
		// Positions in `out` of left delimiters not yet closed.
		let mut opens: Vec<usize> = Vec::new();
		for (i, item) in items.into_iter().enumerate() {
			let sign = match &item.kind {
				NodeKind::Scripts { base, .. } => base.as_ref(),
				_ => &item,
			};
			let after_operand = |from: usize| {
				let invisible = matches!(out[from..].last(), Some(Node { kind: NodeKind::Operator(op), .. })
					if operator_class(op) == OperatorClass::Invisible);
				!invisible && ends_operand(&out[from..])
			};
			let bar = bar_sign(sign);
			let closes = if bar.is_some() {
				// Only a bar opened directly around this one can be its
				// partner.
				opens.last().is_some_and(|&at| bar_sign(&out[at]) == bar && (i + 1 == count || after_operand(at + 1)))
			} else {
				is_close(sign)
			};
			if closes {
				if bar.is_none() {
					// Bars that were opened inside and not closed are not
					// pairs. They are already items of this row.
					while opens.last().is_some_and(|&at| bar_sign(&out[at]).is_some()) {
						opens.pop();
					}
				}
				let scripted = matches!(item.kind, NodeKind::Scripts { .. });
				let Some(open_at) = opens.pop() else {
					out.push(item);
					continue;
				};
				if !self.group_fits(&out[open_at + 1..], depth + opens.len(), scripted) {
					out.push(item);
					continue;
				}
				let body: Vec<Node> = out.drain(open_at + 1..).collect();
				let Some(open) = out.pop() else { continue };
				match item {
					Node { id, kind: NodeKind::Scripts { base, sub, sup, open: open_script } } => {
						let end = self.sink.span(id).end;
						let group = self.group(open, body, Some(*base));
						let start = self.sink.span(group.id).start;
						let kind = NodeKind::Scripts { base: Box::new(group), sub, sup, open: open_script };
						out.push(self.sink.node_with(id, kind, Span::new(start, end)));
					}
					close => {
						let group = self.group(open, body, Some(close));
						out.push(group);
					}
				}
			} else if is_open(&item) || bar_sign(&item).is_some() {
				if bar_sign(&item).is_some() && could_pair_otherwise(&out[opens.last().map_or(0, |at| at + 1)..]) {
					self.sink.diag_full(
						Diagnostic::new(
							DiagnosticCode::AmbiguousSymbol,
							self.sink.span(item.id),
							"read as a left vertical bar",
						)
						.with_alternatives(&["a right vertical bar, with the bars before it paired differently"]),
					);
				}
				if depth + opens.len() < self.sink.max_depth() {
					opens.push(out.len());
				}
				out.push(item);
			} else {
				out.push(item);
			}
		}
		while let Some(open_at) = opens.pop() {
			let bar = bar_sign(&out[open_at]).is_some();
			if bar && in_mrow && (open_at > 0 || out.len() == 1) {
				self.single_bars.push(out[open_at].id);
				continue;
			}
			if !self.group_fits(&out[open_at + 1..], depth + opens.len(), false) {
				continue;
			}
			if bar && ends_operand(&out[opens.last().map_or(0, |at| at + 1)..open_at]) {
				// A single bar, as far as this row shows.
				self.single_bars.push(out[open_at].id);
				continue;
			}
			let body: Vec<Node> = out.drain(open_at + 1..).collect();
			if let Some(open) = out.pop() {
				let group = self.group(open, body, None);
				out.push(group);
			}
		}
		out
	}

	/// Whether `body` can go into a group `depth` constructs deep without the
	/// tree growing too tall. The items are already built, so this makes an
	/// existing subtree deeper. If not, the delimiters stay in the row, and
	/// [`Parser::report_unpaired`] says so.
	fn group_fits(&self, body: &[Node], depth: usize, scripted: bool) -> bool {
		body.iter().all(|item| self.sink.can_enclose(item, depth, scripted))
	}

	/// Reports the delimiters that are still on their own once the whole
	/// tree is built. A delimiter left over in an `<mrow>` may yet find its
	/// partner in the row around it, so this cannot be said any earlier.
	fn report_unpaired(&mut self, root: &Node) {
		// Nothing has closed around the bars in the outermost row, so their
		// partners could still come.
		for item in root.row_items().unwrap_or_default().iter().filter(|item| bar_sign(item).is_some()) {
			if self.single_bars.contains(&item.id) {
				self.sink.diag_full(may_open(item.id, self.sink.span(item.id)));
			}
		}
		let mut unpaired: Vec<(NodeId, bool)> = Vec::new();
		root.walk(&mut |node| {
			let NodeKind::Row(items) = &node.kind else { return };
			for item in items {
				if let NodeKind::Operator(op) = &item.kind {
					if is_close_delimiter(op) {
						unpaired.push((item.id, false));
					} else if is_open_delimiter(op) {
						unpaired.push((item.id, true));
					}
				}
			}
		});
		for (id, open) in unpaired {
			let span = self.sink.span(id);
			let diagnostic = if open {
				// Every left delimiter is paired or begins an unclosed
				// group, unless that would nest too deeply.
				Diagnostic::new(
					DiagnosticCode::NestingTooDeep,
					span,
					"groups are nested too deeply; this delimiter was left unpaired".to_string(),
				)
			} else {
				Diagnostic::new(DiagnosticCode::UnmatchedClose, span, "this right delimiter closes nothing".to_string())
			};
			self.sink.diag_full(diagnostic.with_node(id));
		}
	}

	/// Builds a group from its left delimiter, body, and right delimiter.
	/// The group takes over the left delimiter's id.
	fn group(&mut self, open: Node, body: Vec<Node>, close: Option<Node>) -> Node {
		let open_span = self.sink.span(open.id);
		let NodeKind::Operator(open_text) = open.kind else { return open };
		if let Some(segments) = self.delimiters.get(&open.id) {
			self.sink.set_part(segments.text, Part::Open, "left delimiter");
		}
		let body_end = self.content_end(&body, open_span.end);
		let mut end = body_end;
		let mut close_text = None;
		if let Some(Node { id, kind: NodeKind::Operator(text) }) = close {
			// The right delimiter's node is gone; its text closes the group.
			if let Some(segments) = self.delimiters.remove(&id) {
				self.sink.set_part(segments.text, Part::Close, "right delimiter");
				self.sink.give(segments.all, open.id, false);
			}
			end = self.sink.span(id).end;
			close_text = Some(text);
		}
		let body = self.sink.node(NodeKind::Row(body), Span::new(open_span.end, body_end.max(open_span.end)));
		let kind = NodeKind::Group { open: open_text, body: Box::new(body), close: close_text };
		self.sink.node_with(open.id, kind, Span::new(open_span.start, end.max(open_span.start)))
	}
}

/// Makes double bars of the parallel signs that [`parallels_around`] finds in
/// `items`.
fn parallels_as_bars(items: &mut [Node]) {
	fn sign(node: &mut Node) -> Option<&mut String> {
		match &mut node.kind {
			NodeKind::Operator(op) => Some(op),
			NodeKind::Scripts { base, .. } => sign(base),
			_ => None,
		}
	}
	for at in parallels_around(items) {
		if let Some(op) = sign(&mut items[at]) {
			*op = DOUBLE_BAR.to_string();
		}
	}
}

/// Where the parallel signs in `items` are that stand on either side of
/// something, with nothing before the first for it to relate. MathJax and
/// other converters write `∥` for double bars too.
pub(super) fn parallels_around(items: &[Node]) -> Vec<usize> {
	fn is_parallel(node: &Node) -> bool {
		match &node.kind {
			NodeKind::Operator(op) => op == PARALLEL,
			NodeKind::Scripts { base, .. } => is_parallel(base),
			_ => false,
		}
	}
	let (mut opens, mut found) = (Vec::new(), Vec::new());
	// The last right bar.
	let mut closed = None;
	for i in (0..items.len()).filter(|&i| is_parallel(&items[i])) {
		let after_operand = (i > 0 && closed == Some(i - 1)) || ends_operand(&items[..i]);
		if !after_operand {
			opens.push(i);
		} else if let Some(open) = opens.pop() {
			found.extend([open, i]);
			closed = Some(i);
		}
	}
	found
}

/// Over or under something, `<mo>_</mo>` is a line, and not a blank.
fn line(mut row: Node) -> Node {
	if let NodeKind::Row(items) = &mut row.kind
		&& let [Node { kind: NodeKind::Operator(op), .. }] = items.as_mut_slice()
		&& op == BLANK
	{
		*op = MACRON.to_string();
	}
	row
}

/// True for a length attribute value that is zero, such as `0` or `0px`.
fn is_zero_length(value: &str) -> bool {
	let number = value.trim().trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
	number.parse::<f64>().is_ok_and(|n| n == 0.0)
}
