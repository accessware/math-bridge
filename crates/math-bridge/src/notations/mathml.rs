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
	("forall", "\u{2200}"),
	("ForAll", "\u{2200}"),
	("exist", "\u{2203}"),
	("Exists", "\u{2203}"),
	("not", "\u{00AC}"),
	("and", "\u{2227}"),
	("wedge", "\u{2227}"),
	("or", "\u{2228}"),
	("vee", "\u{2228}"),
	("sim", "\u{223C}"),
	("Tilde", "\u{223C}"),
	("equiv", "\u{2261}"),
	("Congruent", "\u{2261}"),
	("nequiv", "\u{2262}"),
	("NotCongruent", "\u{2262}"),
	("ap", "\u{2248}"),
	("asymp", "\u{2248}"),
	("approx", "\u{2248}"),
	("thkap", "\u{2248}"),
	("TildeTilde", "\u{2248}"),
	("nap", "\u{2249}"),
	("napprox", "\u{2249}"),
	("NotTildeTilde", "\u{2249}"),
	("cong", "\u{2245}"),
	("TildeFullEqual", "\u{2245}"),
	("ncong", "\u{2247}"),
	("NotTildeFullEqual", "\u{2247}"),
	("sime", "\u{2243}"),
	("simeq", "\u{2243}"),
	("TildeEqual", "\u{2243}"),
	("nsime", "\u{2244}"),
	("nsimeq", "\u{2244}"),
	("NotTildeEqual", "\u{2244}"),
	("nsim", "\u{2241}"),
	("NotTilde", "\u{2241}"),
	("prop", "\u{221D}"),
	("propto", "\u{221D}"),
	("Proportional", "\u{221D}"),
	("varpropto", "\u{221D}"),
	("vprop", "\u{221D}"),
	("par", "\u{2225}"),
	("parallel", "\u{2225}"),
	("shortparallel", "\u{2225}"),
	("spar", "\u{2225}"),
	("DoubleVerticalBar", "\u{2225}"),
	("npar", "\u{2226}"),
	("nparallel", "\u{2226}"),
	("nshortparallel", "\u{2226}"),
	("nspar", "\u{2226}"),
	("NotDoubleVerticalBar", "\u{2226}"),
	("nlt", "\u{226E}"),
	("nless", "\u{226E}"),
	("NotLess", "\u{226E}"),
	("ngt", "\u{226F}"),
	("ngtr", "\u{226F}"),
	("NotGreater", "\u{226F}"),
	("nle", "\u{2270}"),
	("nleq", "\u{2270}"),
	("NotLessEqual", "\u{2270}"),
	("nge", "\u{2271}"),
	("ngeq", "\u{2271}"),
	("NotGreaterEqual", "\u{2271}"),
	("ll", "\u{226A}"),
	("Lt", "\u{226A}"),
	("NestedLessLess", "\u{226A}"),
	("gg", "\u{226B}"),
	("Gt", "\u{226B}"),
	("NestedGreaterGreater", "\u{226B}"),
	("there4", "\u{2234}"),
	("therefore", "\u{2234}"),
	("Therefore", "\u{2234}"),
	("because", "\u{2235}"),
	("becaus", "\u{2235}"),
	("Because", "\u{2235}"),
	("lowast", "\u{2217}"),
	("uArr", "\u{21D1}"),
	("Uparrow", "\u{21D1}"),
	("DoubleUpArrow", "\u{21D1}"),
	("dArr", "\u{21D3}"),
	("Downarrow", "\u{21D3}"),
	("DoubleDownArrow", "\u{21D3}"),
	("vArr", "\u{21D5}"),
	("Updownarrow", "\u{21D5}"),
	("DoubleUpDownArrow", "\u{21D5}"),
	("nearr", "\u{2197}"),
	("nearrow", "\u{2197}"),
	("UpperRightArrow", "\u{2197}"),
	("searr", "\u{2198}"),
	("searrow", "\u{2198}"),
	("LowerRightArrow", "\u{2198}"),
	("nwarr", "\u{2196}"),
	("nwarrow", "\u{2196}"),
	("UpperLeftArrow", "\u{2196}"),
	("swarr", "\u{2199}"),
	("swarrow", "\u{2199}"),
	("LowerLeftArrow", "\u{2199}"),
	("rlarr", "\u{21C4}"),
	("rightleftarrows", "\u{21C4}"),
	("RightArrowLeftArrow", "\u{21C4}"),
	("rlhar", "\u{21CC}"),
	("rightleftharpoons", "\u{21CC}"),
	("Equilibrium", "\u{21CC}"),
	("perp", "\u{22A5}"),
	("bottom", "\u{22A5}"),
	("bot", "\u{22A5}"),
	("UpTee", "\u{22A5}"),
	("rarr", "\u{2192}"),
	("rightarrow", "\u{2192}"),
	("RightArrow", "\u{2192}"),
	("larr", "\u{2190}"),
	("leftarrow", "\u{2190}"),
	("LeftArrow", "\u{2190}"),
	("harr", "\u{2194}"),
	("leftrightarrow", "\u{2194}"),
	("LeftRightArrow", "\u{2194}"),
	("uarr", "\u{2191}"),
	("uparrow", "\u{2191}"),
	("UpArrow", "\u{2191}"),
	("darr", "\u{2193}"),
	("downarrow", "\u{2193}"),
	("DownArrow", "\u{2193}"),
	("varr", "\u{2195}"),
	("updownarrow", "\u{2195}"),
	("UpDownArrow", "\u{2195}"),
	("rArr", "\u{21D2}"),
	("Rightarrow", "\u{21D2}"),
	("DoubleRightArrow", "\u{21D2}"),
	("Implies", "\u{21D2}"),
	("lArr", "\u{21D0}"),
	("Leftarrow", "\u{21D0}"),
	("DoubleLeftArrow", "\u{21D0}"),
	("hArr", "\u{21D4}"),
	("Leftrightarrow", "\u{21D4}"),
	("DoubleLeftRightArrow", "\u{21D4}"),
	("iff", "\u{21D4}"),
	("map", "\u{21A6}"),
	("mapsto", "\u{21A6}"),
	("RightTeeArrow", "\u{21A6}"),
	("xrarr", "\u{27F6}"),
	("longrightarrow", "\u{27F6}"),
	("LongRightArrow", "\u{27F6}"),
	("xlarr", "\u{27F5}"),
	("longleftarrow", "\u{27F5}"),
	("LongLeftArrow", "\u{27F5}"),
	("xharr", "\u{27F7}"),
	("longleftrightarrow", "\u{27F7}"),
	("LongLeftRightArrow", "\u{27F7}"),
	("xrArr", "\u{27F9}"),
	("Longrightarrow", "\u{27F9}"),
	("DoubleLongRightArrow", "\u{27F9}"),
	("xlArr", "\u{27F8}"),
	("Longleftarrow", "\u{27F8}"),
	("DoubleLongLeftArrow", "\u{27F8}"),
	("xhArr", "\u{27FA}"),
	("Longleftrightarrow", "\u{27FA}"),
	("DoubleLongLeftRightArrow", "\u{27FA}"),
	("xmap", "\u{27FC}"),
	("longmapsto", "\u{27FC}"),
	("cup", "\u{222A}"),
	("cap", "\u{2229}"),
	("setminus", "\u{2216}"),
	("isin", "\u{2208}"),
	("in", "\u{2208}"),
	("notin", "\u{2209}"),
	("ni", "\u{220B}"),
	("sub", "\u{2282}"),
	("subset", "\u{2282}"),
	("sup", "\u{2283}"),
	("supset", "\u{2283}"),
	("sube", "\u{2286}"),
	("subseteq", "\u{2286}"),
	("supe", "\u{2287}"),
	("supseteq", "\u{2287}"),
	("nsub", "\u{2284}"),
	("nsup", "\u{2285}"),
	("nsube", "\u{2288}"),
	("nsupe", "\u{2289}"),
	("empty", "\u{2205}"),
	("emptyset", "\u{2205}"),
	("varnothing", "\u{2205}"),
	("mid", "\u{2223}"),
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
