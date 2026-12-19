//! Writes the braille review packet: a start page and one page for each area in `items.rs`, which ask a transcriber to check MathBridge's braille.
//!
//! Usage: `cargo run -p review-packet -- FOLDER [COMMIT]`. COMMIT, if it is given, is named on the start page.
//!
//! Every piece of braille in the packet is written by the library when the packet is made. An item is left out, and listed on standard output, if the print read back from its Nemeth or its UEB is not the print it started from and the library did not say so: that is a bug to fix before anyone is asked about it.

mod items;

use std::{collections::HashSet, fmt::Write as _, fs, path::Path, process::ExitCode};

use items::{AREAS, Area, Item};
use mathbridge::{Diagnostic, DiagnosticClass, Notation, Options, braille::unicode_to_ascii};

const ADDRESS: &str = "trypsynth@gmail.com";

/// What the packet shows for one item.
struct Written {
	mathml: String,
	/// What the library said about the print, which only a judgement may have.
	print: Vec<Diagnostic>,
	nemeth: Braille,
	ueb: Braille,
}

/// One code's braille for an item, and what the library said about it.
struct Braille {
	unicode: String,
	ascii: String,
	diagnostics: Vec<Diagnostic>,
}

/// Why an item is not in the packet.
enum Problem {
	/// A fault in `items.rs`.
	Table(String),
	/// A fault in the library: the braille does not give the print again, and the library did not say so.
	ReadBack(String),
}

fn main() -> ExitCode {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let Some(folder) = args.first() else {
		eprintln!("usage: review-packet FOLDER [COMMIT]");
		return ExitCode::FAILURE;
	};
	let commit = args.get(1).map(String::as_str);
	if let Err(problem) = check_ids() {
		eprintln!("{problem}");
		return ExitCode::FAILURE;
	}
	let folder = Path::new(folder);
	if let Err(e) = fs::create_dir_all(folder) {
		eprintln!("cannot make {}: {e}", folder.display());
		return ExitCode::FAILURE;
	}
	let mut counts = Vec::new();
	let mut left_out = Vec::new();
	let mut faults = Vec::new();
	for area in AREAS {
		let mut kept = Vec::new();
		for item in area.items {
			match write_item(item) {
				Ok(written) => kept.push((item, written)),
				Err(Problem::ReadBack(why)) => left_out.push(format!("{}: {why}", item.id)),
				Err(Problem::Table(why)) => faults.push(format!("{}: {why}", item.id)),
			}
		}
		counts.push(kept.len());
		if let Err(e) = fs::write(folder.join(format!("{}.html", area.slug)), area_page(area, &kept)) {
			eprintln!("cannot write {}: {e}", area.slug);
			return ExitCode::FAILURE;
		}
	}
	if !faults.is_empty() {
		eprintln!("Faults in items.rs:");
		for line in &faults {
			eprintln!("  {line}");
		}
		return ExitCode::FAILURE;
	}
	if let Err(e) = fs::write(folder.join("index.html"), start_page(&counts, commit)) {
		eprintln!("cannot write index.html: {e}");
		return ExitCode::FAILURE;
	}
	for (area, count) in AREAS.iter().zip(&counts) {
		println!("{}: {count} items", area.title);
	}
	println!("{} items in all", counts.iter().sum::<usize>());
	if left_out.is_empty() {
		println!("No item was left out.");
	} else {
		println!("Left out, because the braille does not read back as the print and nothing says so:");
		for line in &left_out {
			println!("  {line}");
		}
	}
	ExitCode::SUCCESS
}

/// Checks that every ID is used once and is in its area's series.
fn check_ids() -> Result<(), String> {
	let mut seen = HashSet::new();
	for area in AREAS {
		let prefix = area.items.first().and_then(|i| i.id.split('-').next()).unwrap_or("");
		for item in area.items {
			if !seen.insert(item.id) {
				return Err(format!("{} is used twice", item.id));
			}
			if item.id.split('-').next() != Some(prefix) {
				return Err(format!("{} is not in the {prefix} series of its area", item.id));
			}
		}
	}
	Ok(())
}

/// Writes an item's print and braille, or says why it is left out.
fn write_item(item: &Item) -> Result<Written, Problem> {
	let mut options = Options::default();
	options.mathml.xmlns = false;
	let print = mathbridge::parse(item.latex, Notation::Latex, &options);
	// Only a judgement may be about print that has more than one reading.
	let allowed = |d: &Diagnostic| !item.judgement.is_empty() && d.class() == DiagnosticClass::Ambiguous;
	if let Some(d) = print.diagnostics.iter().find(|d| !allowed(d)) {
		return Err(Problem::Table(format!("the LaTeX {} does not read cleanly: {d}", item.latex)));
	}
	let mathml = print.render(Notation::MathMl, &options).text().to_string();
	let nemeth = braille(print.tree(), Notation::Nemeth, &options, &mathml)?;
	let ueb = braille(print.tree(), Notation::Ueb, &options, &mathml)?;
	Ok(Written { mathml, print: print.diagnostics, nemeth, ueb })
}

/// Writes `tree` in a braille code, and reads it back to see that it gives the same print.
fn braille(tree: &mathbridge::Node, notation: Notation, options: &Options, mathml: &str) -> Result<Braille, Problem> {
	let rendered = mathbridge::render(tree, notation, options);
	let read = mathbridge::parse(rendered.text(), notation, options);
	let same = read.tree().same_structure(tree) || read.render(Notation::MathMl, options).text() == mathml;
	if !same && rendered.diagnostics.is_empty() {
		return Err(Problem::ReadBack(format!("its {} {} reads back as other print", name(notation), rendered.text())));
	}
	Ok(Braille {
		ascii: unicode_to_ascii(rendered.text()),
		unicode: rendered.text().to_string(),
		diagnostics: rendered.diagnostics,
	})
}

fn name(notation: Notation) -> &'static str {
	match notation {
		Notation::Nemeth => "Nemeth",
		Notation::Ueb => "UEB",
		_ => "print",
	}
}

/// Escapes text for HTML.
fn esc(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	for c in text.chars() {
		match c {
			'&' => out.push_str("&amp;"),
			'<' => out.push_str("&lt;"),
			'>' => out.push_str("&gt;"),
			'"' => out.push_str("&quot;"),
			_ => out.push(c),
		}
	}
	out
}

const STYLE: &str = "body { font-family: system-ui, sans-serif; font-size: 1.125rem; line-height: 1.5; max-width: 50rem; margin: 0 auto; padding: 1rem; }
code { font-size: 1rem; }
.braille { font-size: 1.5rem; }
";

fn head(title: &str) -> String {
	format!(
		"<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>\n{STYLE}</style>\n</head>\n<body>\n",
		esc(title)
	)
}

const FOOT: &str = "</body>\n</html>\n";

fn start_page(counts: &[usize], commit: Option<&str>) -> String {
	let mut p = head("MathBridge braille review");
	p.push_str("<main>\n<h1>MathBridge braille review</h1>\n");
	p.push_str(
		"<p>MathBridge is a software library that translates mathematics between braille and print. \
It reads and writes Nemeth, Unified English Braille (UEB), LaTeX, MathML, and other notations of print. \
It is experimental. Its braille follows the Nemeth Code 2022 and the UEB Guidelines for Technical Material, but no transcriber has checked it yet.</p>\n\
<p>This packet asks you to check it. Each page is one area of mathematics, such as fractions or radicals, and has about 8 to 15 items. \
Each item is one expression, in print and in the braille that MathBridge writes for it.</p>\n\
<h2>What we ask</h2>\n\
<p>For each item, tell us whether the braille is right. If it is not, tell us what the braille should be.</p>\n\
<p>You do not need to answer every item. Skip any item or any area that is outside the code you know. \
If you know only Nemeth, or only UEB, check only that code.</p>\n\
<h2>How to send your answers</h2>\n",
	);
	let _ = writeln!(p, "<p>Send your answers by email to <a href=\"mailto:{ADDRESS}\">{ADDRESS}</a>.</p>");
	p.push_str(
		"<p>For each item that is wrong, write its ID, the code, and the braille that it should be. \
For example, if the Nemeth of FRAC-07 is wrong, write <q>FRAC-07 Nemeth wrong, should be</q> and then the braille.</p>\n\
<p>You can write braille as Unicode braille, as ASCII braille, or as dot numbers. You do not need to tell us about items that are right, but you can.</p>\n\
<h2>What each item shows</h2>\n\
<ul>\n\
<li>The ID, such as FRAC-07. An ID stays the same when we make the packet again.</li>\n\
<li>The print, as MathML. Your screen reader or browser shows it as mathematics.</li>\n\
<li>The print as LaTeX.</li>\n\
<li>The Nemeth, as Unicode braille and as ASCII braille.</li>\n\
<li>The UEB, as Unicode braille and as ASCII braille.</li>\n\
<li>What MathBridge reports about the braille, if anything. For example, it reports braille that could be read in two ways.</li>\n\
<li>Where the codes show this expression or give its rule.</li>\n\
<li>For some items, a note that this item is a judgement.</li>\n\
</ul>\n\
<p>The Unicode braille is marked as braille, so a braille display shows its cells as they are. If your screen reader does not speak Unicode braille well, use the ASCII braille.</p>\n\
<h2>Judgements</h2>\n\
<p>Most items are examples from the Nemeth Code or the UEB documents, with the braille made by MathBridge, not copied from the book. \
Some items test a judgement: a place where the codes do not say what to do, and MathBridge made a choice. \
Such an item has a note that says what MathBridge does and why. \
For those items, we want to know what you would write, even if the code does not decide it.</p>\n\
<h2>Sources</h2>\n\
<ul>\n\
<li>Nemeth Code: The Nemeth Braille Code for Mathematics and Science Notation 2022, Braille Authority of North America, with the errata of October 2025.</li>\n\
<li>GTM: Unified English Braille Guidelines for Technical Material, International Council on English Braille, 2014, with its revised sections 1.7 (2025) and 3 (2018).</li>\n\
<li>RUEB: The Rules of Unified English Braille, third edition, International Council on English Braille, 2024.</li>\n\
</ul>\n\
<h2>Areas</h2>\n<ul>\n",
	);
	for (area, count) in AREAS.iter().zip(counts) {
		let _ = writeln!(p, "<li><a href=\"{}.html\">{}</a>, {count} items</li>", area.slug, esc(area.title));
	}
	p.push_str("</ul>\n");
	let _ = writeln!(
		p,
		"<p>MathBridge made this packet itself{}. The source code is at <a href=\"https://github.com/accessware/mathbridge\">github.com/accessware/mathbridge</a>, \
and you can try it at <a href=\"https://accessware.org/mathbridge/\">accessware.org/mathbridge</a>.</p>",
		commit.map(|c| format!(", from commit {}", esc(c))).unwrap_or_default()
	);
	p.push_str("</main>\n");
	p.push_str(FOOT);
	p
}

fn area_page(area: &Area, items: &[(&Item, Written)]) -> String {
	let mut p = head(&format!("{}: MathBridge braille review", area.title));
	let index = AREAS.iter().position(|a| a.slug == area.slug).unwrap_or(0);
	p.push_str("<nav aria-label=\"Packet\">\n<ul>\n<li><a href=\"index.html\">Start page</a></li>\n");
	if let Some(before) = index.checked_sub(1).and_then(|i| AREAS.get(i)) {
		let _ = writeln!(p, "<li>Previous area: <a href=\"{}.html\">{}</a></li>", before.slug, esc(before.title));
	}
	if let Some(after) = AREAS.get(index + 1) {
		let _ = writeln!(p, "<li>Next area: <a href=\"{}.html\">{}</a></li>", after.slug, esc(after.title));
	}
	p.push_str("</ul>\n</nav>\n<main>\n");
	let _ = writeln!(p, "<h1>{}</h1>", esc(area.title));
	let _ = writeln!(p, "<p>{} This page has {} items.</p>", esc(area.intro), items.len());
	for (item, written) in items {
		write_section(&mut p, item, written);
	}
	p.push_str("</main>\n");
	p.push_str(FOOT);
	p
}

fn write_section(p: &mut String, item: &Item, w: &Written) {
	let _ = writeln!(p, "<section aria-labelledby=\"{0}\">\n<h2 id=\"{0}\">{0}</h2>\n<ul>", item.id);
	// In line, so that it stands next to its label, but drawn as a displayed formula is.
	let math = w.mathml.replacen("<math", "<math displaystyle=\"true\"", 1);
	let _ = writeln!(p, "<li>Print: {math}</li>");
	let _ = writeln!(p, "<li>LaTeX: <code>{}</code></li>", esc(item.latex));
	for d in &w.print {
		let _ = writeln!(p, "<li>MathBridge reports about the print: {}</li>", esc(&report(d)));
	}
	braille_lines(p, "Nemeth", &w.nemeth);
	braille_lines(p, "UEB", &w.ueb);
	let mut sources = Vec::new();
	if !item.nemeth.is_empty() {
		sources.push(format!("Nemeth Code, {}", item.nemeth));
	}
	if !item.ueb.is_empty() {
		sources.push(item.ueb.to_string());
	}
	if !sources.is_empty() {
		let _ = writeln!(p, "<li>Source: {}</li>", esc(&sources.join("; ")));
	}
	if !item.judgement.is_empty() {
		let _ = writeln!(p, "<li>Judgement: {}</li>", esc(item.judgement));
	}
	p.push_str("</ul>\n</section>\n");
}

fn braille_lines(p: &mut String, code: &str, b: &Braille) {
	let _ = writeln!(p, "<li>{code}: <span class=\"braille\" lang=\"en-Brai\">{}</span></li>", esc(&b.unicode));
	let _ = writeln!(p, "<li>{code} in ASCII braille: <code>{}</code></li>", esc(&b.ascii));
	for d in &b.diagnostics {
		let _ = writeln!(p, "<li>MathBridge reports about the {code}: {}</li>", esc(&report(d)));
	}
}

/// A diagnostic in words, as sentences, without the byte offsets that its `Display` gives.
fn report(d: &Diagnostic) -> String {
	let mut text = format!("{}: {}.", d.class().name(), d.message);
	// Some messages name the other reading already.
	let others: Vec<&str> = d.alternatives.iter().map(String::as_str).filter(|a| !d.message.contains(a)).collect();
	if !others.is_empty() {
		let _ = write!(text, " Other readings: {}.", others.join("; "));
	}
	text
}

#[cfg(test)]
mod tests {
	use super::*;

	/// What would stop the packet being made. An item left out is listed, not failed: the library's own tests find those.
	#[test]
	fn the_items_are_sound() {
		check_ids().unwrap();
		for item in AREAS.iter().flat_map(|a| a.items) {
			if let Err(Problem::Table(why)) = write_item(item) {
				panic!("{}: {why}", item.id);
			}
		}
	}
}
