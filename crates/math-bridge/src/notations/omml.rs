//! Office Math, the XML that Word keeps its equations in.
//!
//! It is also called OMML, for Office Math Markup Language, and is specified
//! in section 22.1 of Part 1 of ECMA-376 (ISO/IEC 29500), *Office Open XML
//! File Formats*. This module reads and writes the content of one
//! `<m:oMath>`. Taking that out of a `.docx` file and putting it in are no
//! part of it.
//!
//! * This file: the options and the characters of accents.
//! * `parser`: recursive descent over the tokens of the crate's XML
//!   tokenizer, and the splitting of runs into numerals, letters, and signs.
//! * `render`: a tree walk.

mod parser;
mod render;

use crate::{Options, Parsed, Rendered, symbols as sym, tree::Node};

/// The namespace of Office Math.
pub const NAMESPACE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

/// The namespace of the rest of a Word document.
const WORD_NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// Settings for reading and writing Office Math.
#[derive(Clone, Debug)]
pub struct OmmlOptions {
	/// Whether the `<m:oMath>` element that is written declares the namespace
	/// of its prefix. True by default; turn it off for an equation that goes
	/// into a document that declares it, as a Word document does.
	pub xmlns: bool,
}

impl Default for OmmlOptions {
	fn default() -> Self {
		OmmlOptions { xmlns: true }
	}
}

pub(crate) fn parse(input: &str, options: &Options) -> Parsed {
	parser::parse(input, options)
}

pub(crate) fn render(tree: &Node, options: &Options) -> Rendered {
	render::render(tree, options)
}

/// The marks that `<m:acc>` puts over an expression, as the tree has them,
/// and the combining characters it wants for them (22.1.2.20).
const ACCENTS: &[(&str, &str)] = &[
	(sym::HAT, "\u{0302}"),
	(sym::CARON, "\u{030C}"),
	(sym::TILDE, "\u{0303}"),
	(sym::ONE_DOT, "\u{0307}"),
	(sym::TWO_DOTS, "\u{0308}"),
	(sym::THREE_DOTS, "\u{20DB}"),
	(sym::RING, "\u{030A}"),
	(sym::RIGHT_ARROW, "\u{20D7}"),
	(sym::LEFT_ARROW, "\u{20D6}"),
	(sym::TWO_WAY_ARROW, "\u{20E1}"),
];

/// A combining double line over an expression, which is two bars in the tree.
const DOUBLE_OVERLINE: &str = "\u{033F}";

/// A space with no width. Word shows a dotted box for a part of an equation
/// with nothing in it, and none for a part with only this in it: it says
/// that the part is meant to be empty.
const BLANK_PART: char = '\u{200B}';
