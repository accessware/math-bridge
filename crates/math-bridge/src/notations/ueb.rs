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
//! The words in `contractions` are written and read contracted; every other
//! word is spelled out. The contractions of function names such as `sin`,
//! which GTM 9 (2014) has outside grade 1, are read.
//!
//! # Structure
//!
//! * `symbols`: tables of signs, as data.
//! * `contractions`: the words that are contracted, and their forms.
//! * `parser`: braille to tree, by recursive descent. UEB brackets what it
//!   encloses (fractions, radicals, and anything more than one item in a
//!   script), so its structure nests as the tree does.
//! * `render`: tree to braille, in two steps. The tree is first flattened
//!   into signs; then the capitals and grade 1 indicators, which depend on
//!   everything between two spaces, are worked out and written.

mod contractions;
mod parser;
mod render;
pub(crate) mod symbols;

pub use super::options::UebOptions;
use crate::{Options, Parsed, Rendered, tree::Node};

pub(crate) fn parse(input: &str, options: &Options) -> Parsed {
	parser::parse(input, options)
}

pub(crate) fn render(tree: &Node, options: &Options) -> Rendered {
	render::render(tree, options)
}
