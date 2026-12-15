//! Writes the published examples that this crate is tested against as one
//! JSON file, for other braille translators to test against too.
//!
//! ```text
//! cargo run -p math-bridge --example corpus > corpus.json
//! ```
//!
//! Each example is a print expression and its braille, from the code book or
//! rulebook that the braille is quoted from. The braille, and the numbers that
//! find each example, belong to the publishers named under `sources`, and are
//! not covered by this repository's MIT licence. The LaTeX is a transcription
//! of each example's print, made for this project.
//!
//! An example's `kind` says how far it goes:
//!
//! * `pair`: the print and the braille correspond, in both directions.
//! * `ambiguous`: the braille is the book's, but the same cells could be read
//!   as something else as well; `note` says what.
//! * `alternative`: braille that the rules also allow for this print. A
//!   translator should read it as this print, and may write it otherwise.
//! * `braille only`: an example with no print here, because the print has
//!   something LaTeX cannot say plainly; `description` says what.
//!
//! `context` is set where the braille depends on what surrounds it, as in a
//! grade 1 passage. `note` is anything else a translator should know.

use math_bridge::braille::ascii_to_unicode;

#[path = "../tests/support/code_book.rs"]
mod code_book;
#[path = "../tests/support/ueb_book.rs"]
#[allow(dead_code)]
mod ueb_book;

struct Source {
	key: &'static str,
	code: &'static str,
	title: &'static str,
	publisher: &'static str,
	edition: &'static str,
	notice: &'static str,
	url: &'static str,
}

const SOURCES: &[Source] = &[
	Source {
		key: "nemeth-2022",
		code: "nemeth",
		title: "The Nemeth Braille Code for Mathematics and Science Notation 2022",
		publisher: "Braille Authority of North America",
		edition: "2022, with the errata approved in October 2025",
		notice: "© 2022 by The Braille Authority of North America. All Rights reserved. This material may be duplicated, \
		         but not altered or sold.",
		url: "https://www.brailleauthority.org/nemeth-code",
	},
	Source {
		key: "rueb-2024",
		code: "ueb",
		title: "The Rules of Unified English Braille",
		publisher: "International Council on English Braille",
		edition: "Third edition, 2024",
		notice: "Copyright: Third Edition © 2024, International Council on English Braille.",
		url: "https://iceb.org/",
	},
	Source {
		key: "gtm-2014",
		code: "ueb",
		title: "Unified English Braille Guidelines for Technical Material",
		publisher: "International Council on English Braille",
		edition: "2008 version updated August 2014, with its errata",
		notice: "",
		url: "https://iceb.org/",
	},
	Source {
		key: "gtm-1.7-2025",
		code: "ueb",
		title: "Unified English Braille Guidelines for Technical Material, section 1.7",
		publisher: "International Council on English Braille",
		edition: "Revised July 2025",
		notice: "",
		url: "https://iceb.org/",
	},
	Source {
		key: "gtm-3-2018",
		code: "ueb",
		title: "Unified English Braille Guidelines for Technical Material, section 3",
		publisher: "International Council on English Braille",
		edition: "Revised October 2018",
		notice: "",
		url: "https://iceb.org/",
	},
	Source {
		key: "bana-ueb-math-2026",
		code: "ueb",
		title: "Guidance on Transcribing Mathematics and Science in UEB",
		publisher: "Braille Authority of North America",
		edition: "Approved May 2026",
		notice: "",
		url: "https://www.brailleauthority.org/",
	},
];

struct Example<'a> {
	source: &'static str,
	reference: &'a str,
	latex: Option<&'a str>,
	description: Option<&'a str>,
	ascii: &'a str,
	kind: &'static str,
	context: Option<&'static str>,
	note: Option<&'static str>,
}

/// Which UEB document a reference such as `GTM 13.2` or `RUEB 9.1.3` is in.
fn ueb_source(reference: &str) -> &'static str {
	let section = |prefix: &str| {
		reference.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', ' ']))
	};
	if reference.starts_with("RUEB") {
		"rueb-2024"
	} else if reference.starts_with("BANA") {
		"bana-ueb-math-2026"
	} else if section("GTM 1.7") {
		"gtm-1.7-2025"
	} else if section("GTM 3") {
		"gtm-3-2018"
	} else if reference.starts_with("GTM") {
		"gtm-2014"
	} else {
		panic!("no source for the UEB reference {reference:?}")
	}
}

fn nemeth<'a>(
	rows: &'a [(&'a str, &'a str, &'a str)],
	kind: &'static str,
	note: Option<&'static str>,
) -> Vec<Example<'a>> {
	rows.iter()
		.map(|&(reference, latex, ascii)| Example {
			source: "nemeth-2022",
			reference,
			latex: Some(latex),
			description: None,
			ascii,
			kind,
			context: None,
			note,
		})
		.collect()
}

fn ueb<'a>(
	rows: &'a [(&'a str, &'a str, &'a str)],
	kind: &'static str,
	context: Option<&'static str>,
	note: Option<&'static str>,
) -> Vec<Example<'a>> {
	rows.iter()
		.map(|&(reference, latex, ascii)| Example {
			source: ueb_source(reference),
			reference,
			latex: Some(latex),
			description: None,
			ascii,
			kind,
			context,
			note,
		})
		.collect()
}

/// Rows of an example's braille and what its print has, with no LaTeX.
fn braille_only<'a>(
	source: impl Fn(&str) -> &'static str,
	rows: impl Iterator<Item = (&'a str, &'a str, &'a str)>,
) -> Vec<Example<'a>> {
	rows.map(|(reference, ascii, description)| Example {
		source: source(reference),
		reference,
		latex: None,
		description: Some(description),
		ascii,
		kind: "braille only",
		context: None,
		note: None,
	})
	.collect()
}

fn examples() -> Vec<Example<'static>> {
	let mut all = Vec::new();
	all.extend(nemeth(code_book::EXAMPLES, "pair", None));
	all.extend(nemeth(code_book::LONE_SIGNS, "pair", Some("A sign on its own, with nothing on either side.")));
	all.extend(nemeth(code_book::SPACED_SHAPES, "pair", None));
	all.extend(nemeth(
		code_book::DOUBTFUL_WORDS,
		"ambiguous",
		Some("Words or abbreviations: the same cells are letters side by side, and a hyphen is a minus sign."),
	));
	all.extend(nemeth(
		code_book::DOUBTFUL_LEFT_SCRIPTS,
		"ambiguous",
		Some(
			"A left script after a right script (Rule 14.5.2). The same cells are a right script displaced to the \
			 right (Rule 14.11.2).",
		),
	));
	all.extend(nemeth(
		code_book::DOUBTFUL_QUOTATIONS,
		"ambiguous",
		Some(
			"In quotation marks: a function name with no space after it (Rule 18.1), or `.k`, which is both an \
			 equals sign and a kappa.",
		),
	));
	all.extend(nemeth(
		code_book::DOUBTFUL_SHAPES,
		"ambiguous",
		Some(
			"A shape that stands for a sign of operation left out (Rule 17.10.2). Print does not show that it is \
			 not a sign of comparison.",
		),
	));
	all.extend(nemeth(
		code_book::UNSPACED_FUNCTION_NAMES,
		"ambiguous",
		Some("A function name with no space after it (Rule 18.1): the letters could be letters side by side."),
	));
	all.extend(nemeth(
		code_book::DIAGONAL_FRACTIONS,
		"pair",
		Some(
			"The print has a diagonal fraction line (Rule 13.2.2), which LaTeX's \\frac does not show. The braille is \
			 for that.",
		),
	));
	all.extend(braille_only(|_| "nemeth-2022", code_book::LOOKALIKES.iter().copied()));

	all.extend(ueb(ueb_book::EXAMPLES, "pair", None, None));
	all.extend(ueb(ueb_book::TRAILING_SIGNS, "pair", None, Some("Ends in a sign, as the charge of an ion does.")));
	all.extend(ueb(ueb_book::LONE_ARROWS, "pair", None, Some("An arrow on its own, with nothing on either side.")));
	all.extend(ueb(
		ueb_book::WITHIN_GRADE1,
		"pair",
		Some("grade 1 passage"),
		Some("Printed inside a grade 1 passage, whose indicators are on lines of their own."),
	));
	all.extend(ueb(
		ueb_book::DOUBTFUL,
		"ambiguous",
		None,
		Some("A ratio sign is the cell of a colon, and a full stop after a numeral that of a decimal point."),
	));
	all.extend(ueb(
		ueb_book::OTHER_PLACEMENTS,
		"alternative",
		None,
		Some(
			"Grade 1 indicators placed in another way that the rules allow, or allowed before the 2025 revision \
			 of GTM 1.7.",
		),
	));
	all.extend(braille_only(ueb_source, ueb_book::UNSUPPORTED.iter().map(|&(r, b, d)| (r, b, d))));
	all
}

/// `text` as a JSON string.
fn json(text: &str) -> String {
	let mut out = String::from("\"");
	for c in text.chars() {
		match c {
			'"' => out.push_str("\\\""),
			'\\' => out.push_str("\\\\"),
			'\n' => out.push_str("\\n"),
			c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
			c => out.push(c),
		}
	}
	out.push('"');
	out
}

fn optional(text: Option<&str>) -> String {
	text.map_or_else(|| "null".to_string(), json)
}

fn main() {
	let mut out = String::new();
	out.push_str("{\n");
	out.push_str(&format!(
		"  \"description\": {},\n",
		json(
			"Print and braille examples from the braille code books, for testing translators. The braille and the \
			 references belong to the publishers named under sources. The LaTeX is a transcription of each \
			 example's print, made for math-bridge (https://github.com/accessware/math-bridge)."
		)
	));
	out.push_str("  \"sources\": [\n");
	for (i, s) in SOURCES.iter().enumerate() {
		out.push_str(&format!(
			"    {{\"key\": {}, \"code\": {}, \"title\": {}, \"publisher\": {}, \"edition\": {}, \"notice\": {}, \
			 \"url\": {}}}{}\n",
			json(s.key),
			json(s.code),
			json(s.title),
			json(s.publisher),
			json(s.edition),
			optional(Some(s.notice).filter(|n| !n.is_empty())),
			json(s.url),
			if i + 1 < SOURCES.len() { "," } else { "" }
		));
	}
	out.push_str("  ],\n  \"examples\": [\n");
	let all = examples();
	for (i, e) in all.iter().enumerate() {
		let code = SOURCES.iter().find(|s| s.key == e.source).map_or("", |s| s.code);
		out.push_str(&format!(
			"    {{\"code\": {}, \"source\": {}, \"reference\": {}, \"kind\": {}, \"latex\": {}, \"description\": {}, \
			 \"braille\": {}, \"ascii\": {}, \"context\": {}, \"note\": {}}}{}\n",
			json(code),
			json(e.source),
			json(e.reference),
			json(e.kind),
			optional(e.latex),
			optional(e.description),
			json(&ascii_to_unicode(e.ascii)),
			json(e.ascii),
			optional(e.context),
			optional(e.note),
			if i + 1 < all.len() { "," } else { "" }
		));
	}
	out.push_str("  ]\n}\n");
	print!("{out}");
}
