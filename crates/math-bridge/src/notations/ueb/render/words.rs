//! Words and abbreviations in UEB, spelled out.
//!
//! GTM 1.7.6 prefers words "in their usual contracted form". Which
//! contractions a word takes depends on how it is divided and pronounced
//! (RUEB 10.7.3, 10.11), which its letters do not say, so this crate uses
//! none. That is correct braille in grade 1 mode, as in the passages of GTM
//! 1.7.5 (c), and wherever no contraction could be used, as in most units.

use super::{Kind, Linearizer, Token};
use crate::{
	braille::Cell,
	letters,
	map::Part,
	symbols::{self as sym, OperatorClass, operator_class},
	tree::{Node, NodeKind},
	ueb::symbols::{self as ueb, PUNCTUATION, sign_for},
	words::{ends_in_text, is_abbreviation, is_text},
};

impl Linearizer {
	pub(super) fn text(&mut self, node: &Node, text: &str) {
		let allowed = |c: char| c.is_ascii_alphabetic() || " .-',;:?".contains(c);
		let other = text.chars().find(|&c| !allowed(c));
		if other.is_some() || !text.contains(|c: char| c.is_ascii_alphabetic()) {
			let what = other.map_or_else(|| "no letters".to_string(), |c| format!("{c:?}"));
			self.unsupported(node, format!("the text {text:?} has {what} in it, and was left out"));
			return;
		}
		if text.starts_with(|c: char| c.is_ascii_alphabetic()) && self.last().is_some_and(Kind::is_operand) {
			// `Δspeed` has no space in GTM 1.7.9.
			let delta = self.tokens.last().is_some_and(|t| {
				matches!(t.kind, Kind::Letter { greek: true, capital: true }) && t.cells == ueb::cells("d")
			});
			if !delta {
				self.space(node.id);
			}
		}
		for (i, c) in text.chars().enumerate() {
			let part = Part::Char(i as u32);
			if let Some(letter) = letters::letter_spelling(c) {
				let kind = Kind::Letter { greek: false, capital: letter.capital };
				self.push(kind, vec![letter.cell], node.id, part, "text");
			} else if c == ' ' {
				let kind = Kind::Space;
				self.tokens.push(Token {
					kind,
					cells: vec![Cell::BLANK],
					node: node.id,
					part,
					label: "space",
					face: None,
				});
			} else if c == ',' {
				self.push(Kind::Comma, vec![ueb::COMMA], node.id, part, "comma");
			} else if let Some(sign) = sign_for(PUNCTUATION, c.encode_utf8(&mut [0; 4])) {
				self.sign(Kind::Punctuation, sign, node.id, part);
			} else if c == '-' {
				self.push(Kind::Hyphen, vec![ueb::HYPHEN], node.id, part, "hyphen");
			} else {
				self.push(Kind::Symbol, vec![ueb::TERMINATOR], node.id, part, "apostrophe");
			}
		}
	}
}

/// True if `unit` is the unit of `quantity`. GTM 3.1.5 (2018): signs of
/// operation may be spaced in "an expression which includes spaces between
/// quantities and their units". In its examples those straight after a unit
/// are, so they are here.
pub(super) fn is_unit(quantity: &Node, unit: &Node) -> bool {
	let text = match &unit.kind {
		NodeKind::Scripts { base, .. } => &base.kind,
		kind => kind,
	};
	let NodeKind::Text(text) = text else { return false };
	match &quantity.kind {
		NodeKind::Number(_) | NodeKind::Fraction { .. } => true,
		NodeKind::Operator(op) if op != sym::BLANK && op != sym::QUESTION => false,
		_ => !ends_in_text(quantity) && is_abbreviation(text.trim_end_matches([',', ';', ':', '?'])),
	}
}

/// True if `op` is spaced by GTM 3.1.5. Its examples do not have the slash of
/// `km/h`, which GTM 2.10 leaves unspaced, or a dot between two units.
pub(super) fn may_be_spaced(op: &str) -> bool {
	matches!(operator_class(op), OperatorClass::Operation | OperatorClass::Sign)
		&& !matches!(op, sym::SLASH | sym::DOT | sym::BAR)
}

/// True if `node` is text of more than one character, which is more than
/// one item.
pub(super) fn is_long_text(node: &Node) -> bool {
	is_text(node) && !matches!(&node.kind, NodeKind::Text(text) if is_one_letter(text))
}

pub(super) fn is_one_letter(text: &str) -> bool {
	text.len() == 1 && text.bytes().all(|b| b.is_ascii_alphabetic())
}

/// True if the letters of a word, in lower case, could be contracted, so that
/// spelling them out calls for grade 1 mode. It says so too often and not too
/// seldom: an indicator that is not needed is correct (RUEB 5.10).
pub(super) fn could_be_contracted(word: &str, before_mark: bool) -> bool {
	let inside = |part: &str, from: usize, to_end: bool| {
		word.match_indices(part).any(|(i, _)| i >= from && (to_end || i + part.len() < word.len()))
	};
	if before_mark && ueb::LOWER_WORDSIGNS.contains(&word) {
		// RUEB 10.12.2 prints `1 in.` so.
		return false;
	}
	ueb::WORDSIGNS.contains(&word)
		|| ueb::LOWER_WORDSIGNS.contains(&word)
		|| ueb::GROUPSIGNS.iter().any(|part| word.contains(part))
		|| ueb::MIDDLE_GROUPSIGNS.iter().any(|part| inside(part, 1, false))
		|| ueb::FIRST_GROUPSIGNS.iter().any(|part| word.len() > part.len() && word.starts_with(part))
		|| ueb::FINAL_GROUPSIGNS.iter().any(|part| inside(part, 1, true))
}
