# Fuzzing

Three targets for [`cargo fuzz`](https://rust-fuzz.github.io/book/cargo-fuzz.html), which needs nightly Rust and does not run on Windows without extra work:

- `text`: any text in any notation is read, and written in all six, without a panic. Nothing is lost, and the tree, the segments, and the maps are valid.
- `round_trip`: what was read with nothing to report is the same after it is written and read again, in each notation and through each of the others.
- `editing`: two texts of one expression, braille and print, are edited in turn, as in the web page. Both stay whole, the one that was not edited says what the edited one does, and a cursor anywhere is carried to the other.

They make the same checks as the property tests, from `tests/support/` in the library. What they add is that inputs are changed with an eye to what code they reach.

```text
cd fuzz
cargo run --example seeds corpus/text corpus/round_trip corpus/editing
cargo +nightly fuzz run round_trip -- -dict=pieces.dict -max_len=402
cargo +nightly fuzz run text -- -dict=pieces.dict -max_len=402
cargo +nightly fuzz run editing -- -dict=pieces.dict -max_len=402
```

The library has no unsafe code, so `-s none`, which leaves out the address sanitizer and is faster, loses little.

An input is a letter for the notation (`l` LaTeX, `m` MathML, `n` Nemeth, `u` UEB, `a` AsciiMath, `o` Office Math, `w` UnicodeMath), a character for the options (`@` for the default ones), and the text: `l@x^2`. An input for `editing` is a letter for the braille code (`n` or `u`), one for the print (`l`, `a`, `w`, or `m`), the print, and then a line for each edit; `decode_edits` in `src/lib.rs` describes it. To see what is wrong with some inputs, with the shortest first:

```text
cargo run --release --example replay artifacts/*/*
```

A fault that is found becomes an ordinary test in `tests/regressions.rs`.
