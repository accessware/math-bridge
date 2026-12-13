//! The notations, one module for each.
//!
//! Each has a parser, a renderer, its options, and its tables of symbols.
//! They do not refer to each other: what they share is the tree, the modules
//! beside this one, and a check that the braille writers have in common. [`parse`](crate::parse) and
//! [`render`](crate::render) call the right one for a
//! [`Notation`](crate::Notation).

pub mod asciimath;
pub mod latex;
pub mod mathml;
pub mod nemeth;
pub mod omml;
pub mod ueb;

pub(crate) mod read_back;
