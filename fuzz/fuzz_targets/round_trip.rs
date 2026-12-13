//! What was read without any complaint is the same after it is written and
//! read again, in each notation and through each of the others.

#![no_main]

use libfuzzer_sys::{Corpus, fuzz_target};
use math_bridge::{Limits, parse};
use math_bridge_fuzz::{
	decode,
	equivalence::{check_read_back, check_through_others},
};

fuzz_target!(|data: &[u8]| -> Corpus {
	let Some((notation, mut options, text)) = decode(data) else { return Corpus::Reject };
	// What is written can be nested more deeply than a low limit lets the
	// reader go, and nothing is wrong with that.
	options.limits = Limits::default();
	let parsed = parse(text, notation, &options);
	if parsed.diagnostics.is_empty() {
		check_read_back(&parsed.tree, &options);
		check_through_others(&parsed.tree, &options);
	}
	Corpus::Keep
});
