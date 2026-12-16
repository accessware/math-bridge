# Roadmap

This is a list of directions, roughly in the order they seem worth
taking. None of it is promised, and the order should give way to what
braille readers and transcribers say they need.

## First: review by people who read and write braille mathematics

The most valuable next step is not code. Certified transcribers, and braille
readers who use Nemeth or UEB for mathematics, should look at the output for the
current subset, at the judgements listed in `docs/limitations.md`, and at
how unfinished input is presented. Their corrections come before
everything below. The web page in `web/` is there to make that easy: it needs no installation, and
a link to it can carry an expression.

## Widening the subset

In rough order of how often the notation occurs:

1. **Angle brackets**, `⟨1, 2⟩`, for vectors. The OpenStax calculus books
   use them in about a thousand formulas.
2. **More contracted words in UEB.** 160 are written and read, from a list worked out
   by hand. Capitalised words, words with an apostrophe or a hyphen, and the rest of
   English are spelled out.
3. **Words with a slash**, such as `m/s` in `\text`, read as a unit over a
   unit in every notation.
4. **The rest of the omission signs**: omitted signs and digits.
5. **The style of a fraction line**: diagonal and bevelled fractions as
   something the tree keeps, not only reads.
6. **Numerals and words in a typeface**, such as a bold zero vector. Letters are done.
7. **Spatial arrangements**: matrices, piecewise functions, systems of
   equations, aligned work. These need a two-dimensional braille layout and
   are a large step; they are most of what the OpenStax books have that is
   not read (`<mtable>`, in about 4,400 formulas).

Each addition should come with its code-book examples in the tests before
it is called supported.

## Other notations

- **Word documents**: a separate tool that takes the equations out of a `.docx` file and
  puts them in, so that the library keeps to the equations themselves. Before it, someone
  with Word should look at what the library writes.
- **UnicodeMath in Word.** The reader follows Unicode Technical Note 28; what Word
  itself builds from the same text has still to be compared. Matrices, equation
  arrays, boxes, phantoms, and colour are kept but not read.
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
- Fuzzing that runs for long and by itself. The targets are in `fuzz/`.
- Bindings: JavaScript, Python, Swift, and Kotlin are in `bindings/`. A C API would go beside
  them, on the same layer in `bindings/api`. None is published to a package registry
  yet.
- A larger comparison corpus for the MathCAT tool, and a second oracle.
- The comparison with the AsciiMath reference implementation as a tool that can
  be run again, as the one for MathCAT can.
- Benchmarks, before any optimization.

## Not planned

- Meaning. The library translates notation, and will not try to decide
  what an expression means.
- Speech. Other projects do this well.
- Typesetting or rendering.
