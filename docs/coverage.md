# Notation coverage

This document says exactly what MathBridge reads and writes in each
notation, which rules of the Nemeth Code it implements, and which tests
stand behind each of them. Anything not listed here is not supported.
Unsupported input is never dropped silently: it is kept in the tree as an
unknown node and reported with a diagnostic of class `unsupported`.

The subset is small on purpose. See `docs/limitations.md` for what is
missing and for the places where the library's reading of a rule is its
own, and `docs/roadmap.md` for what might come next.

## What the shared tree can hold

| Construct | Notes |
|---|---|
| Numbers | ASCII digits with at most one decimal point, which may come first (`.5`) or last (`3.`). |
| Identifiers | English letters, lower case and capital, and Greek letters, lower case and capital. One letter each. |
| Signs of operation | `+`, `−`, `±`, `∓`, `×`, `⋅`, `÷`, `/`. |
| Signs of comparison | `=`, `≠`, `<`, `>`, `≤`, `≥`. |
| Groups | `( )`, `[ ]`, and `{ }`, closed or still open. |
| Fractions | A numerator over a denominator, with a horizontal line. |
| Radicals | Square roots and roots with an index. |
| Scripts | A superscript, a subscript, or both, on the right of a base. |
| Nesting | Any of the above inside any other, to a depth of 64. |
| Unfinished forms | Each of the above with a part missing or not yet closed. |

## LaTeX

### Read

| Input | Read as |
|---|---|
| Digits and `.` | A number. Under a script or as an unbraced argument, one digit, as in TeX. |
| Letters | One identifier each. |
| `+ - * / = < >` | Operators. `-` is read as the minus sign U+2212. `*` is kept as written and is not a supported sign in Nemeth. |
| `\pm \mp \times \cdot \div` | Signs of operation. |
| `\le \leq \ge \geq \ne \neq \lt \gt` | Signs of comparison. |
| `\alpha` to `\omega`, `\varepsilon`, `\varphi`, and the capital Greek letters that have commands | Identifiers. |
| `( ) [ ]`, `\{ \}`, `\lbrace \rbrace \lbrack \rbrack \lparen \rparen` | Delimiters, paired into groups. |
| `\left`, `\right` | Passed over; the delimiter after them is read as usual. `\left.` and `\right.` are null delimiters. |
| `{ ... }` | Invisible grouping. It is kept only where it changes what a script attaches to. |
| `\frac{}{}`, `\dfrac`, `\tfrac` | A fraction. The size variants are read as `\frac`. |
| `\sqrt{}`, `\sqrt[]{}` | A radical. |
| `^`, `_` | Scripts. |
| Spaces, `\,` `\:` `\;` `\!` `\ ` `\quad` `\qquad` | Passed over. |
| `$ ... $`, `$$ ... $$` around the whole input | Passed over. |

Anything else is reported. A command that is not known is `unsupported`,
unless the input ends with it and it is the beginning of a known command,
in which case it is `incomplete`.

### Written

`\frac` and `\sqrt` always have braces. A script is written without braces
only when it is a single digit, letter, or Greek-letter command. `≤`, `≥`,
and `≠` are written `\le`, `\ge`, and `\ne`. By default, braces that the
source left open are closed (`Unclosed::Close`); parentheses never are.

## Presentation MathML

### Read

| Element | Read as |
|---|---|
| `<math>`, `<mrow>` | A row. `<mrow>` has no printed form and its children join the row around it. |
| `<mn>` | A number. |
| `<mi>` | An identifier. |
| `<mo>` | An operator or a delimiter. Delimiters are paired into groups within a row. |
| `<mfrac>` | A fraction. With `linethickness="0"` or `bevelled="true"` it is not a fraction with a horizontal line and is reported as unsupported. |
| `<msqrt>`, `<mroot>` | A radical. |
| `<msub>`, `<msup>`, `<msubsup>` | Scripts. |

Namespace prefixes are ignored. Character references (`&#x3B1;`,
`&#945;`) and the entity names in the table in `mathml.rs` (97 names, the
predefined XML entities and the names for the characters in this subset)
are decoded. All attributes other than the two on `<mfrac>` above are
ignored.

Reported as unsupported: `<mtext>`, `<mspace>`, `<ms>`, `<mglyph>`,
`<mfenced>`, `<menclose>`, `<mstyle>`, `<merror>`, `<mpadded>`,
`<mphantom>`, `<munder>`, `<mover>`, `<munderover>`, `<mmultiscripts>`,
`<mprescripts>`, `<none>`, `<mtable>`, `<mtr>`, `<mlabeledtr>`, `<mtd>`,
`<maction>`, `<semantics>`, `<annotation>`, and `<annotation-xml>`. Any
other element name is reported as unknown. Content MathML is not read.

The reader is tolerant: input may stop anywhere, including inside a tag.
It is not a conforming XML parser (see `docs/limitations.md`).

### Written

Always well formed. The root is `<math>` with the MathML namespace (an
option turns the attribute off). A group is `<mrow><mo>(</mo>...<mo>)</mo></mrow>`.
A part that is missing is written as an empty `<mrow>`.

## Nemeth

The authority is *The Nemeth Braille Code for Mathematics and Science
Notation 2022* (Braille Authority of North America), with the errata
approved in October 2025. Rule and example numbers below are that book's.
The braille is read and written without the opening and closing Nemeth
Code indicators that surround Nemeth inside UEB text; switching between
codes is outside this library.

Braille may be given as Unicode braille patterns or as ASCII braille, and
is written as either.

### Rules implemented, and the examples that test them

Each row names a rule, what the library does about it, and the code-book
examples in the test suite that exercise it. The examples are the table in
`crates/math-bridge/tests/support/code_book.rs`. For every one of them the
tests in `tests/nemeth_spec.rs` require that the print is written as
exactly the book's braille, that the book's braille is read as exactly
that print, and that neither direction gives any diagnostic.

The section given for each example is the section of the book it appears
under, found by a script over the book's text. If a section number here is
wrong, the script is wrong; the example number is the reference.

| Rule | What is implemented | Examples tested |
|---|---|---|
| 3.2 | Digits in the lower part of the cell; the decimal point. | 3-5, 3-6 |
| 3.3 | The numeric indicator: at the start, after a space, and after a minus sign in either of those places; not after a grouping sign. | 3-11, 3-12, 3-14, 3-24, 3-25, 3-31, 3-46 |
| 3.4.1 | No numeric indicator elsewhere. | 3-49, 3-50, 3-51, 3-52, 3-53, 3-54 |
| 4.6.5 | A fraction inside grouping signs. | 4-30 |
| 5.1 | The capitalization indicator before a capital letter. | 5-2, 14-43, 14-44 |
| 6.2 | The Greek-letter indicator; the Greek alphabet. | 6-1 (three letters), 6-6 |
| 6.3.1, 6.4.7, 6.4.8, 6.4.9 | The English-letter indicator for a letter standing alone, and not for a letter next to a comparison sign or enclosed in grouping signs. | 6-31. See the note below. |
| 13.2 | Simple fractions: opening indicator, horizontal line, closing indicator. | 13-1, 13-2, 13-3, 13-4 |
| 13.3.2 | The slash as a sign of operation outside fraction indicators. | 13-10, 13-11, 13-12, 13-13, 13-14, 13-15 |
| 13.4 | Mixed numbers: a whole number followed by a fraction of whole numbers. | 13-8, 13-18, 13-20, 13-22 |
| 13.6 | Complex fractions, with one dot 6 before each indicator. | 13-23, 13-24, 13-25, 13-27 |
| 13.7 | Fractions at a script level. | 13-31 |
| 14.4 | Level indicators for superscripts and subscripts, of any order. | 14-3, 14-4, 14-6 to 14-20 |
| 14.6 | A numeric subscript on a letter, written without the subscript indicator. | 14-36, 14-37, 14-40, 14-42, 14-43, 14-44, 14-46, 14-48, 14-49, 14-53, 14-54, 14-55 |
| 14.8 | The baseline indicator when the level returns to the baseline; not before a space (14.8.7). | 14-64, 14-65, 14-66, 14-91, 14-92 |
| 14.9.1 | The level in effect inside radicals, fractions, and grouping signs, and restating it. | 14-95, 14-96, 14-97, 14-98, 14-101, 14-102 |
| 14.10 | Numeric subscripts within grouping signs. | 14-116, 14-117 |
| 14.11.1 | A subscript and a superscript on the same base: the subscript first. | 14-121, 14-123 |
| 14.11.2 | Scripts that are not simultaneous, separated by the baseline indicator. | 14-124, 14-125, 14-128 |
| 16.1 | The radical sign and the termination indicator. | 16-1 to 16-7 |
| 16.2 | The index of a radical. | 16-10, 16-11, 16-12, 16-13 |
| 16.3 | Radicals inside radicals: the order-of-radical indicator. | 16-14, 16-15, 16-16, 16-17, 19-39 |
| 19 | Parentheses, brackets, and braces. | 19-9, 19-10, 19-36, 19-37 |
| 20 | The signs of operation `+ − ± ∓ × ⋅ ÷ /`, unspaced. | 20-1, 20-10, 20-39, 20-40, 20-41, 20-42 |
| 20.6 | A dot 5 between a plus and a minus sign printed side by side. | 20-36, 20-37, 20-38 |
| 21 | The signs of comparison `= ≠ < > ≤ ≥`, with a space on each side (21.13). | 21-26, 21-29, the comparison signs in 3-14, 3-24, 14-91, 14-92, and 16-16, and 21-1 (a sign on its own, tested separately) |
| 24.1.b | A dot 5 between a letter and a numeral on the baseline. | 24-1, 24-2, 24-3 |
| 24.1.c | A dot 5 between a numeric subscript and a numeral on the baseline. | 24-5, 24-6 |
| 24.1.f | A dot 5 between two comparison signs printed side by side. | 24-11 |
| 24.1.g | A dot 5 after a decimal point that is followed by something other than a digit. | 24-15, 24-16, 24-17 |

Notes:

- **The English-letter indicator.** The library's subset has no words and
  no punctuation, so the only case of Rule 6.3.1 that arises is an
  expression that is one letter and nothing else. That case is implemented
  from the text of the rule; the examples in the book for it are letters in
  running text, which the library does not read, so it has no code-book
  example of its own in the tests. Example 6-31 tests the opposite case
  (no indicator next to a comparison sign).
- **`≤` and `≥`.** The cells are taken from the symbol list of Rule 21 and
  from Examples 21-38 and 25-82, where the signs appear inside larger
  expressions that are outside the subset. The tests check them only in
  round trips and in the golden tests.
- **Rule 24.1.e** was deleted by the errata, together with Examples 24-9
  and 24-10. The dot 5 between plus and minus signs is Rule 20.6.

### Read and reported, on purpose

These are in the book and outside the subset. The library recognises them
well enough not to misread them as something else, keeps the cells, and
reports them. Each has code-book examples in `tests/nemeth_spec.rs`.

| What | Rule | Reported as | Examples tested |
|---|---|---|---|
| A diagonal fraction line inside fraction indicators | 13.2.2 | Read as a horizontal line; `unsupported`, saying that the difference is not kept. | 13-6, 13-7, 13-9, 13-19, 13-21, 13-26 |
| Left superscripts and subscripts | 14.5 | `unsupported` | 14-23 to 14-26, 14-122, 14-126, 14-127 |
| A script that may be a left script of what follows, or a later script of what came before | 14.5, 14.11.2, 24.1.d | `ambiguous` | 14-34, 14-35, 14-103, 14-104, 14-105, 24-7, 24-8 |
| Modified expressions, a letter used as a digit, and other braille that resembles supported braille | 15, 3.6, and others | `unsupported`, and never `malformed` | 8-37, 14-99, 15-79, 19-17, 24-4 |

### Input that breaks the rules

The reader accepts braille that breaks a rule when what was meant is
still clear, and reports it as `malformed`: digits with no numeric
indicator, a closing indicator at the wrong level, a fraction line that
does not match its opening indicator, a termination indicator with no
radical open. These behaviours are the library's own; the book describes
correct braille and has nothing to say about them. They are tested in the
unit tests of `nemeth/parser.rs`.

## Where each kind of evidence is

| Tests | What they establish |
|---|---|
| `tests/nemeth_spec.rs` with `tests/support/code_book.rs` | Nemeth output and input agree with 128 examples from the code book, in both directions, and 26 more examples, outside the subset or with more than one reading, are reported the intended way. |
| `tests/golden.rs` | Twenty-nine expressions translate exactly in all six directions; forty-three unfinished or faulty inputs give the expected output and the expected classes of diagnostic. The braille in this file was written by the library, not taken from the book. |
| `tests/mapping.rs` | Which text corresponds to which, and where a cursor goes, for chosen cases in every direction. |
| `tests/robustness.rs` | For every prefix, every suffix, every single deletion, and every single insertion of representative expressions in each notation: no panic, nothing lost, well-formed trees, valid segments and maps. Deep nesting and long input are bounded. |
| `tests/properties.rs` | The same invariants for generated text; generated expressions survive being written and read back in each notation, and through each other notation. |
| `tests/regressions.rs` | Each fault those tests found, as a fixed case. |
| Unit tests in `src/` | The pieces: offsets, the tree, the source map, the XML tokenizer, and each parser and renderer. |
| `tools/mathcat-diff` | Agreement with MathCAT; see below. |

Round-trip tests state which equivalence they check; the levels are
defined in `docs/architecture.md`. In short: the code-book and golden
tests check exact text; the property tests check that the tree is the same
after writing and reading, for trees the target notation can write without
any diagnostic.

## Comparison with MathCAT

`tools/mathcat-diff` writes each expression as Nemeth and as MathML with
this library, gives the MathML to MathCAT 0.7.8, and compares the two
brailles. Over the 128 code-book examples and 18 further expressions, the
two programs write the same braille for 145 of 146.

The one difference is Example 13-25, a fraction whose numerator and
denominator are each written with a slash. The book writes it with
complex-fraction indicators, and so does this library. MathCAT writes
simple-fraction indicators for the MathML this library gives it, in which
the slashes are `<mo>/</mo>`; other MathML for the same print might be
treated differently.

This comparison covers only expressions inside this library's subset,
which is a small part of what MathCAT handles, and it measures agreement,
not correctness: where the two agree they could both be wrong, which is
why the code-book examples are the primary tests. To run it:

```text
cd tools/mathcat-diff
cargo run            # the full report
cargo run -- brief   # only the differences
cargo test           # fails if the differences are not the recorded ones
```
