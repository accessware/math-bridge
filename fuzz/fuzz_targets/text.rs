//! Any text in any notation is read and written in all of them without a
//! panic, with nothing lost, and with a valid tree, segments, and map.

#![no_main]

use libfuzzer_sys::{Corpus, fuzz_target};
use math_bridge_fuzz::{checks::check_everything, decode};

fuzz_target!(|data: &[u8]| -> Corpus {
	let Some((notation, options, text)) = decode(data) else { return Corpus::Reject };
	check_everything(text, notation, &options);
	Corpus::Keep
});
