//! Presentation MathML.
//!
//! Reads and writes the token elements `<mn>`, `<mi>`, and `<mo>` and the
//! layout elements `<mrow>`, `<mfrac>`, `<msqrt>`, `<mroot>`, `<msub>`,
//! `<msup>`, and `<msubsup>`, inside an optional `<math>`. Any other element
//! is kept whole as an unknown node and reported. `docs/coverage.md` has the
//! details.
//!
//! * This file: the options, the entity table, and text escaping.
//! * `xml`: a small tokenizer for XML that tolerates markup cut off or
//!   broken in the middle. It is not a conforming XML parser and does not
//!   try to be: no DTDs, no namespaces beyond ignoring prefixes, no
//!   validation.
//! * `parser`: recursive descent over the tokens.
//! * `render`: a tree walk.

mod parser;
mod render;
mod xml;

use crate::{Options, Parsed, Rendered, tree::Node};

/// The MathML namespace.
pub const NAMESPACE: &str = "http://www.w3.org/1998/Math/MathML";

/// Settings for reading and writing MathML.
#[derive(Clone, Debug)]
pub struct MathMlOptions {
	/// Whether the `<math>` element that is written declares the MathML
	/// namespace. True by default; turn it off for MathML embedded in HTML,
	/// where the declaration is unnecessary.
	pub xmlns: bool,
}

impl Default for MathMlOptions {
	fn default() -> Self {
		MathMlOptions { xmlns: true }
	}
}

pub(crate) fn parse(input: &str, options: &Options) -> Parsed {
	parser::parse(input, options)
}

pub(crate) fn render(tree: &Node, options: &Options) -> Rendered {
	render::render(tree, options)
}

/// Named character references this crate decodes: the five XML built-ins,
/// and the HTML and MathML names for the characters in its subset. The
/// values are those of the W3C's *XML Entity Definitions for Characters*,
/// checked against the HTML5 entity table.
static ENTITIES: &[(&str, &str)] = &[
	("amp", "&"),
	("lt", "<"),
	("gt", ">"),
	("quot", "\""),
	("apos", "'"),
	("plus", "+"),
	("minus", "\u{2212}"),
	("times", "\u{00D7}"),
	("divide", "\u{00F7}"),
	("div", "\u{00F7}"),
	("PlusMinus", "\u{00B1}"),
	("pm", "\u{00B1}"),
	("plusmn", "\u{00B1}"),
	("MinusPlus", "\u{2213}"),
	("mp", "\u{2213}"),
	("mnplus", "\u{2213}"),
	("sdot", "\u{22C5}"),
	("middot", "\u{00B7}"),
	("centerdot", "\u{00B7}"),
	("le", "\u{2264}"),
	("leq", "\u{2264}"),
	("ge", "\u{2265}"),
	("geq", "\u{2265}"),
	("ne", "\u{2260}"),
	("equals", "="),
	("InvisibleTimes", "\u{2062}"),
	("it", "\u{2062}"),
	("ApplyFunction", "\u{2061}"),
	("af", "\u{2061}"),
	("InvisibleComma", "\u{2063}"),
	("ic", "\u{2063}"),
	("lpar", "("),
	("rpar", ")"),
	("lsqb", "["),
	("lbrack", "["),
	("rsqb", "]"),
	("rbrack", "]"),
	("lcub", "{"),
	("lbrace", "{"),
	("rcub", "}"),
	("rbrace", "}"),
	("sol", "/"),
	("excl", "!"),
	("prime", "\u{2032}"),
	("Prime", "\u{2033}"),
	("tprime", "\u{2034}"),
	("hellip", "\u{2026}"),
	("mldr", "\u{2026}"),
	("ctdot", "\u{22EF}"),
	("cdots", "\u{22EF}"),
	("alpha", "\u{03B1}"),
	("beta", "\u{03B2}"),
	("gamma", "\u{03B3}"),
	("delta", "\u{03B4}"),
	("epsilon", "\u{03B5}"),
	("epsi", "\u{03B5}"),
	("epsiv", "\u{03F5}"),
	("varepsilon", "\u{03F5}"),
	("straightepsilon", "\u{03F5}"),
	("zeta", "\u{03B6}"),
	("eta", "\u{03B7}"),
	("theta", "\u{03B8}"),
	("iota", "\u{03B9}"),
	("kappa", "\u{03BA}"),
	("lambda", "\u{03BB}"),
	("mu", "\u{03BC}"),
	("nu", "\u{03BD}"),
	("xi", "\u{03BE}"),
	("omicron", "\u{03BF}"),
	("pi", "\u{03C0}"),
	("rho", "\u{03C1}"),
	("sigma", "\u{03C3}"),
	("tau", "\u{03C4}"),
	("upsilon", "\u{03C5}"),
	("upsi", "\u{03C5}"),
	("phi", "\u{03C6}"),
	("phiv", "\u{03D5}"),
	("varphi", "\u{03D5}"),
	("straightphi", "\u{03D5}"),
	("chi", "\u{03C7}"),
	("psi", "\u{03C8}"),
	("omega", "\u{03C9}"),
	("Alpha", "\u{0391}"),
	("Beta", "\u{0392}"),
	("Gamma", "\u{0393}"),
	("Delta", "\u{0394}"),
	("Epsilon", "\u{0395}"),
	("Zeta", "\u{0396}"),
	("Eta", "\u{0397}"),
	("Theta", "\u{0398}"),
	("Iota", "\u{0399}"),
	("Kappa", "\u{039A}"),
	("Lambda", "\u{039B}"),
	("Mu", "\u{039C}"),
	("Nu", "\u{039D}"),
	("Xi", "\u{039E}"),
	("Omicron", "\u{039F}"),
	("Pi", "\u{03A0}"),
	("Rho", "\u{03A1}"),
	("Sigma", "\u{03A3}"),
	("Tau", "\u{03A4}"),
	("Upsilon", "\u{03A5}"),
	("Phi", "\u{03A6}"),
	("Chi", "\u{03A7}"),
	("Psi", "\u{03A8}"),
	("Omega", "\u{03A9}"),
];

/// Replaces character references in `raw` with the characters they stand
/// for. A reference that is unknown, malformed, or cut off is left as
/// written and listed in the second result.
pub(crate) fn decode(raw: &str) -> (String, Vec<&str>) {
	let mut out = String::with_capacity(raw.len());
	let mut unknown = Vec::new();
	let mut rest = raw;
	while let Some(amp) = rest.find('&') {
		out.push_str(&rest[..amp]);
		let tail = &rest[amp..];
		// A reference is `&`, a short run of name characters, and `;`.
		let body_len = tail[1..].bytes().take(40).take_while(|b| b.is_ascii_alphanumeric() || *b == b'#').count();
		let body = &tail[1..1 + body_len];
		let terminated = tail[1 + body_len..].starts_with(';');
		let decoded = if !terminated {
			None
		} else if let Some(hex) = body.strip_prefix("#x").or_else(|| body.strip_prefix("#X")) {
			u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).filter(|c| *c != '\0').map(String::from)
		} else if let Some(decimal) = body.strip_prefix('#') {
			decimal.parse::<u32>().ok().and_then(char::from_u32).filter(|c| *c != '\0').map(String::from)
		} else {
			ENTITIES.iter().find(|(name, _)| *name == body).map(|(_, value)| value.to_string())
		};
		let len = 1 + body_len + usize::from(terminated);
		match decoded {
			Some(text) => out.push_str(&text),
			None => {
				out.push_str(&tail[..len]);
				unknown.push(&tail[..len]);
			}
		}
		rest = &tail[len..];
	}
	out.push_str(rest);
	(out, unknown)
}

/// Appends `text` to `out` with the characters XML reserves escaped.
pub(crate) fn escape(text: &str, out: &mut String) {
	for c in text.chars() {
		match c {
			'&' => out.push_str("&amp;"),
			'<' => out.push_str("&lt;"),
			'>' => out.push_str("&gt;"),
			c => out.push(c),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn decoding() {
		assert_eq!(decode("a &lt; b"), ("a < b".to_string(), vec![]));
		assert_eq!(decode("&#x2212;&#8722;&minus;"), ("\u{2212}\u{2212}\u{2212}".to_string(), vec![]));
		assert_eq!(decode("&InvisibleTimes;"), ("\u{2062}".to_string(), vec![]));
		assert_eq!(decode("&nosuch;x"), ("&nosuch;x".to_string(), vec!["&nosuch;"]));
		assert_eq!(decode("&alph"), ("&alph".to_string(), vec!["&alph"]));
		assert_eq!(decode("&#xD800;"), ("&#xD800;".to_string(), vec!["&#xD800;"]), "a surrogate is not a character");
		assert_eq!(decode("&#0;"), ("&#0;".to_string(), vec!["&#0;"]));
		assert_eq!(decode("& &"), ("& &".to_string(), vec!["&", "&"]));
		assert_eq!(decode("é&"), ("é&".to_string(), vec!["&"]));
	}

	#[test]
	fn escaping() {
		let mut out = String::new();
		escape("a<b&c>d−", &mut out);
		assert_eq!(out, "a&lt;b&amp;c&gt;d−");
	}

	#[test]
	fn entity_names_are_unique() {
		for (i, (a, _)) in ENTITIES.iter().enumerate() {
			for (b, _) in &ENTITIES[i + 1..] {
				assert_ne!(a, b);
			}
		}
	}
}
