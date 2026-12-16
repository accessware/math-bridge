//! Reads every formula of an OpenStax book with math-bridge, writes it in
//! every notation, reads that back, and groups what goes wrong.
//!
//! ```text
//! git clone --depth 1 --filter=blob:none --sparse https://github.com/openstax/osbooks-college-algebra-bundle
//! cd osbooks-college-algebra-bundle && git sparse-checkout set --no-cone '/modules/**/*.cnxml'
//! cargo run --release -- PATH/osbooks-college-algebra-bundle report.txt
//! ```
//!
//! The books are under licences of their own, and none of their text is in
//! this repository: the tool reads a copy that you fetch. The books' source
//! is CNXML, with the formulas in Presentation MathML in the namespace
//! prefix `m:`.
//!
//! A formula counts as clean when it is read without a diagnostic, written
//! in each notation without one, and read back from each without one as the
//! same tree. One read with only notes of ambiguity is still taken through
//! the notations, and counts as clean if nothing more is said of it there.

use std::{
	collections::{BTreeMap, HashSet},
	fs,
	path::Path,
};

use math_bridge::{DiagnosticClass, Notation, Options, parse, translate};

/// Collects the `<m:math>` elements of every `.cnxml` file under `dir`, as
/// MathML in no prefix, with the white space between elements taken out.
fn formulas(dir: &Path, out: &mut Vec<String>) {
	let Ok(entries) = fs::read_dir(dir) else { return };
	let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
	entries.sort();
	for path in entries {
		if path.is_dir() {
			formulas(&path, out);
		} else if path.extension().is_some_and(|e| e == "cnxml") {
			let Ok(text) = fs::read_to_string(&path) else { continue };
			let mut rest = text.as_str();
			while let Some(start) = rest.find("<m:math") {
				let Some(len) = rest[start..].find("</m:math>") else { break };
				let raw = &rest[start..start + len + "</m:math>".len()];
				let xml = raw.replace("<m:", "<").replace("</m:", "</");
				let xml = xml.replacen("<math", "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"", 1);
				out.push(xml.split_whitespace().collect::<Vec<_>>().join(" ").replace("> <", "><"));
				rest = &rest[start + len..];
			}
		}
	}
}

/// A diagnostic's message, cut short, as the name of its group.
fn key(message: &str) -> String {
	message.chars().take(160).collect()
}

fn main() {
	let mut args = std::env::args().skip(1);
	let (Some(dir), report) = (args.next(), args.next()) else {
		eprintln!("usage: openstax-check BOOK_DIRECTORY [REPORT_FILE]");
		std::process::exit(2);
	};
	let mut all = Vec::new();
	formulas(Path::new(&dir), &mut all);
	let occurrences = all.len();
	let mut seen = HashSet::new();
	all.retain(|f| seen.insert(f.clone()));

	let options = Options::default();
	let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
	let (mut read_clean, mut all_clean) = (0, 0);
	for mathml in &all {
		let print = parse(mathml, Notation::MathMl, &options);
		let latex = translate(mathml, Notation::MathMl, Notation::Latex, &options);
		let show = format!("{}   {}", latex.text(), mathml);
		for d in &print.diagnostics {
			groups.entry(format!("read: {:?}: {}", d.code, key(&d.message))).or_default().push(show.clone());
		}
		if print.diagnostics.iter().any(|d| d.class() != DiagnosticClass::Ambiguous) {
			continue;
		}
		let mut clean = print.diagnostics.is_empty();
		read_clean += usize::from(clean);
		for notation in Notation::ALL {
			let t = translate(mathml, Notation::MathMl, notation, &options);
			let shown = format!("{show}\n      -> {}", t.text());
			for d in &t.rendered.diagnostics {
				clean = false;
				groups
					.entry(format!("write {notation:?}: {:?}: {}", d.code, key(&d.message)))
					.or_default()
					.push(shown.clone());
			}
			let back = parse(t.text(), notation, &options);
			if !back.tree.same_structure(&print.tree) {
				clean = false;
				groups
					.entry(format!("round trip {notation:?}: read back as something else"))
					.or_default()
					.push(format!("{shown}\n      tree {}\n      back {}", print.tree, back.tree));
				continue;
			}
			// Notes of ambiguity that the source had too are expected.
			let expected = |d: &&math_bridge::Diagnostic| {
				d.class() == DiagnosticClass::Ambiguous && print.diagnostics.iter().any(|p| p.code == d.code)
			};
			for d in back.diagnostics.iter().filter(|d| !expected(d)) {
				clean = false;
				groups
					.entry(format!("round trip {notation:?}: read back with {:?}: {}", d.code, key(&d.message)))
					.or_default()
					.push(shown.clone());
			}
		}
		all_clean += usize::from(clean);
	}

	let mut sorted: Vec<_> = groups.into_iter().collect();
	sorted.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
	let summary = format!(
		"{occurrences} formulas, {} different. Read without a diagnostic: {read_clean}. Through every notation and back \
		 without one: {all_clean}. {} groups of problems.",
		all.len(),
		sorted.len()
	);
	println!("{summary}");
	let Some(report) = report else { return };
	let mut text = format!("{summary}\n\nEach group, largest first, with its shortest examples.\n\n");
	for (name, mut examples) in sorted {
		text.push_str(&format!("== {} x {name}\n", examples.len()));
		examples.sort_by_key(String::len);
		for example in examples.iter().take(6) {
			text.push_str(&format!("   {example}\n"));
		}
	}
	fs::write(&report, text).expect("the report could not be written");
}
