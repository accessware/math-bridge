//! Two texts of one expression, edited in turn, stay whole and linked, and every cursor position can be carried across.

#![no_main]

use libfuzzer_sys::{Corpus, fuzz_target};
use mathbridge::Options;
use mathbridge_fuzz::{decode_edits, editing::check_edits};

fuzz_target!(|data: &[u8]| -> Corpus {
	let Some((braille, print, start, edits)) = decode_edits(data) else { return Corpus::Reject };
	check_edits(braille, print, start, &edits, &Options::default());
	Corpus::Keep
});
