//! Runs the checks of both targets on files, such as those in `artifacts/`,
//! and prints what each has to say, the shortest input first.
//!
//! ```text
//! cargo run --release --example replay artifacts/*/*
//! ```

use std::{fs, panic, process::ExitCode};

use math_bridge::{Limits, Options, parse};
use math_bridge_fuzz::{
	checks::check_everything,
	decode,
	equivalence::{check_read_back, check_through_others},
};

fn main() -> ExitCode {
	let mut inputs: Vec<Vec<u8>> = std::env::args().skip(1).filter_map(|path| fs::read(path).ok()).collect();
	inputs.sort_by_key(Vec::len);
	let mut failures = 0;
	for input in &inputs {
		let Some((notation, options, text)) = decode(input) else { continue };
		println!("{notation} {text:?}");
		let result = panic::catch_unwind(|| {
			check_everything(text, notation, &options);
			let options = Options { limits: Limits::default(), ..options.clone() };
			let parsed = parse(text, notation, &options);
			if parsed.diagnostics.is_empty() {
				check_read_back(&parsed.tree, &options);
				check_through_others(&parsed.tree, &options);
			}
		});
		failures += usize::from(result.is_err());
	}
	println!("{} inputs, {failures} failures", inputs.len());
	ExitCode::from(u8::from(failures > 0))
}
