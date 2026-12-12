//! Unified English Braille (UEB), as used for mathematics.
//!
//! The rules implemented here are taken from the International Council on
//! English Braille's *Guidelines for Technical Material* (2014, cited as
//! GTM), with its revised sections 3 (2018) and 1.7 (2025), and from *The
//! Rules of Unified English Braille*, third edition, 2024 (cited as RUEB).
//! `docs/coverage.md` lists which sections are covered.
//!
//! Only the mathematics is handled, on one braille line. The text around it
//! is taken to be contracted (grade 2) braille, which is what decides where
//! grade 1 indicators go, unless [`UebOptions::grade1`] says otherwise.
//! Words are spelled out. Contractions are not read or written, with one
//! exception: function names such as `sin`, which the GTM contracts outside
//! grade 1.
//!
//! # Structure
//!
//! * `symbols`: tables of signs, as data.
//! * `parser`: braille to tree, by recursive descent. UEB brackets what it
//!   encloses (fractions, radicals, and anything more than one item in a
//!   script), so its structure nests as the tree does.
//! * `render`: tree to braille, in two steps. The tree is first flattened
//!   into signs; then the capitals and grade 1 indicators, which depend on
//!   everything between two spaces, are worked out and written.

mod parser;
mod render;
pub(crate) mod symbols;

use crate::{Options, Parsed, Rendered, Unclosed, braille::BrailleEncoding, tree::Node};

/// Settings for reading and writing UEB.
#[derive(Clone, Debug)]
pub struct UebOptions {
	/// How the braille being parsed is encoded. `None`, the default, treats
	/// the input as Unicode braille if it contains any braille pattern and
	/// as ASCII braille otherwise.
	pub input: Option<BrailleEncoding>,
	/// How to encode the braille that is written. Unicode by default.
	pub output: BrailleEncoding,
	/// What to do about fractions, radicals, and groups the source left
	/// open. The default, [`Unclosed::AsTyped`], writes no closing sign.
	pub unclosed: Unclosed,
	/// True if grade 1 mode is already in effect around the mathematics, as
	/// in a work that uses no contractions (RUEB 5.11.1) or one that puts
	/// all technical expressions in grade 1 (GTM 1.7.7). The only grade 1
	/// indicators then needed are those before the letters a to j after a
	/// digit. False by default.
	pub grade1: bool,
}

impl Default for UebOptions {
	fn default() -> Self {
		UebOptions { input: None, output: BrailleEncoding::Unicode, unclosed: Unclosed::AsTyped, grade1: false }
	}
}

pub(crate) fn parse(input: &str, options: &Options) -> Parsed {
	parser::parse(input, options)
}

pub(crate) fn render(tree: &Node, options: &Options) -> Rendered {
	render::render(tree, options)
}
