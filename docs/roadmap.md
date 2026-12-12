# Roadmap

This is a list of directions, roughly in the order they seem worth
taking. None of it is promised, and the order should give way to what
braille readers and transcribers say they need.

## First: review by people who read and write braille mathematics

The most valuable next step is not code. Certified transcribers, and braille
readers who use Nemeth or UEB for mathematics, should look at the output for the
current subset, at the judgements listed in `docs/limitations.md`, and at
how unfinished input is presented. Their corrections come before
everything below.

## Widening the subset

In rough order of how often the notation occurs:

1. **More signs**: the remaining comparison signs, arrows, the quantifiers and
   the signs of logic, and double vertical bars.
2. **Other punctuation, and words and abbreviations**, which need the
   punctuation indicator and the rules for words in Nemeth.
3. **Left scripts, and scripts above and below** (Rule 14.5 and the
   modifier rules). The tree needs places for them.
4. **Modified expressions** (Rule 15): bars, hats, and limits above and
   below large operators, and with them `lim`, `max`, and `min`.
5. **Omission signs and the long dash**, which several of the code book's
   examples of lists use.
6. **The style of a fraction line**: diagonal and bevelled fractions as
   something the tree keeps, not only reads.
7. **Typefaces.**
8. **Spatial arrangements**: matrices, aligned work. These need a
   two-dimensional braille layout and are a large step.

Each addition should come with its code-book examples in the tests before
it is called supported.

## Other notations

- **ASCIIMath**, as a second linear print notation.
- **Other national braille codes** (French, Spanish, and others), each
  from its own authority's specification. UEB was the test of whether a
  second code fits; `docs/architecture.md` says what it showed.
- **Contracted UEB**, so that mathematics and words can be read together.
- **Surrounding text**: Nemeth inside UEB with the switch indicators, and
  LaTeX math inside a document. This is a layer above the library as it
  stands.

## Interactive editing

- **Structure-aware editing**: operations such as "delete this fraction"
  or "move to the denominator" that an editor could offer on top of the
  tree and the source map.
- **Stable identity across edits**, so that a selection or an
  annotation can follow a node from one parse to the next.
- **Incremental reparsing**, if and when expressions get large enough to
  need it. The session interface already hides how the parse is obtained.
- **Offering the alternatives** of an ambiguous reading in a form an
  editor can present and the user can choose between.

## Engineering

- Run the tests on WebAssembly, Android, and iOS, where the library is so
  far only compiled.
- Fuzzing with coverage guidance, beyond the property tests.
- Bindings (C, WebAssembly, Python, Swift, Kotlin), once the API has
  settled enough to be worth binding.
- A larger comparison corpus for the MathCAT tool, and a second oracle.
- Benchmarks, before any optimization.

## Not planned

- Meaning. The library translates notation, and will not try to decide
  what an expression means.
- Speech. Other projects do this well.
- Typesetting or rendering.
