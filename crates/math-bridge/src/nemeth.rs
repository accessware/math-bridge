//! Nemeth braille.
//!
//! The rules implemented here are taken from *The Nemeth Braille Code for
//! Mathematics and Science Notation 2022* (Braille Authority of North
//! America), as amended by its October 2025 errata. Comments cite the rule
//! that justifies each decision, and `docs/coverage.md` lists exactly which
//! rules are covered and which are not.
//!
//! Only the mathematics is handled: what goes between the opening and closing
//! Nemeth Code indicators, on one braille line. The switch indicators
//! themselves, literary text, line division, and spatial arrangements are out
//! of scope.
//!
//! # Structure
//!
//! * `symbols`: tables of signs, as data.
//! * `parser`: braille to tree. One pass over the cells with an explicit
//!   stack, because Nemeth's structure is carried by indicators that say what
//!   level or construct is in effect from here on, not by brackets.
//! * `render`: tree to braille, in two steps. The tree is first flattened
//!   into the signs it needs, each tagged with the level it sits at; then the
//!   signs are written out, and the indicators that depend on neighbours
//!   (numeric, level, multipurpose, English-letter) and the spaces are added.

mod parser;
mod render;
pub(crate) mod symbols;

use crate::{Options, Parsed, Rendered, Unclosed, braille::BrailleEncoding, tree::Node};

/// Settings for reading and writing Nemeth.
#[derive(Clone, Debug)]
pub struct NemethOptions {
	/// How the braille being parsed is encoded. `None`, the default, treats
	/// the input as Unicode braille if it contains any braille pattern and
	/// as ASCII braille otherwise.
	pub input: Option<BrailleEncoding>,
	/// How to encode the braille that is written. Unicode by default.
	pub output: BrailleEncoding,
	/// What to do about fractions and radicals the source left open. The
	/// default, [`Unclosed::AsTyped`], writes no closing indicator, so that
	/// a braille reader sees exactly how far the expression has got.
	pub unclosed: Unclosed,
}

impl Default for NemethOptions {
	fn default() -> Self {
		NemethOptions { input: None, output: BrailleEncoding::Unicode, unclosed: Unclosed::AsTyped }
	}
}

/// One step away from the baseline: down into a subscript or up into a
/// superscript. A level is a sequence of steps (Rule 14).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Step {
	Sub,
	Sup,
}

pub(crate) fn parse(input: &str, options: &Options) -> Parsed {
	parser::parse(input, options)
}

pub(crate) fn render(tree: &Node, options: &Options) -> Rendered {
	render::render(tree, options)
}
