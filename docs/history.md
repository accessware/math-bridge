# History

What adding notations showed about the design, in the order they came. `docs/architecture.md` describes the design as it is; this is how it got there, and what each step found wrong with it.

## What adding UEB showed

UEB was added to test this design, over the subset that Nemeth already had.

What held. The translation core, the segments, the diagnostics, and the sessions did not change, and no code for any pair of notations was needed. The eight kinds of node that stand for notation were enough: simultaneous and nested scripts, primes as the beginning of a superscript, and bars as a group all carried over.

What was wrong, and was fixed.

- *An open script had no place in the tree.* A fraction and a radical record that they are unfinished, and a script did not, so `x^{a+b` written back as typed came out as `x^{a+b}`. LaTeX had this fault from the beginning. Nemeth could not show it, because its scripts have no closing sign. UEB has one, and it was being supplied when nobody had typed it.
- *The LaTeX renderer left out braces in the wrong places.* A `}` closes the innermost brace, so an open brace can be left open only at the very end of the text. A property test now writes every prefix of an expression back in its own notation, for LaTeX and UEB, and requires the same tree.
- *The Greek letters belonged to Nemeth.* The table was in `nemeth/symbols.rs`, though both codes spell the letters alike.
- *A cursor in the middle of a closing mark* (inside `</mfrac>`) could land outside the structure that the mark closes.

Single vertical bars, later. Both codes space the bar that means "such that" and not the one that means "divides" or "given", and print shows them alike. So the tree has two operators, U+2223 for the first and `|` for the second. The braille readers tell them apart by the spaces. The print readers read every bar first, and then `bars.rs` settles which each one is from where it stands, and reports the ones in doubt. The print writers use the same function to report a bar that will come back as the other kind.

Quantifiers, logic, and arrows, later. These fitted the tree as it was, as operators. What they needed was one more class of operator: a sign such as `∀` stands before what it applies to, so it needs an operand on its right and none on its left. The tilde is in that class, or is a comparison, by whether an operand comes before it, and every reader and writer asks that same question. `∃!` is two operators, since that is what print has, and the Nemeth renderer and parser turn the second into the bar that the code asks for.

Punctuation, later. The marks are operators in the class the comma had to itself. The ratio sign is a comparison of its own, U+2236, since Nemeth gives it other cells than the colon, and print and UEB do not. It is settled as a single bar is: the LaTeX and MathML readers read a colon, `bars.rs` says from where it stands whether it is a ratio sign, and the writers use the same function. The tree does not keep the spaces around punctuation, which both codes take from print. That is a loss, and `docs/limitations.md` says what is written instead.

Words, later. These needed a node, `Text`. Print shows by its typeface that `ft` is feet and not f times t, and braille does not: the cells are the same. So the difference is in the tree, and the Nemeth reader has to find it. It goes by the spaces first, since no product has one, and then by the two lists in `words.rs`; what rests on the lists alone is reported as `ambiguous`. The Nemeth writer reads back what it wrote when there are words in it, as the UEB writer always does, and reports what would come back as something else. `read_back.rs` is the code they share.

Every writer reads back, later. Fuzzing showed that the Nemeth writer had to read back more than words. A script on a sign, for one, is the same braille as a script on the left of what comes next. Print has such cases too: LaTeX makes a dash of two hyphens in text, and a `{` on its own in the tree reads as the first of a pair. So `render` now reads back what it wrote in every notation, when nothing in the tree is unfinished. It costs a second parse.

A check like this could hide a writer's mistake behind a report. So a property test requires that it finds nothing in ordinary expressions in print, and another that it finds little in Nemeth.

The check leaves out what the writer has reported already, and what was read differently because of it, such as what follows a bar read as opening a pair. The rest of the expression is still compared. A difference inside something that already carries a report counts as that report again.

Quotation marks and dashes, later. They are operators, in two classes of their own and in the comma's. A pair of marks is not a group: print often has one without the other, and what is between them need not be an expression (`“+”`). Print has them inside text, where braille has them between words, so the print readers share a pass, `quotes.rs`, that takes text apart at them and settles which way a straight mark faces. In Nemeth the marks share their cells with a digit, a question mark, and the empty set. The reader keeps a list of the marks that are open and uses it, with the rules for the two indicators, to tell them apart (`nemeth/parser/quotes.rs`). One that nothing closes is reported.

Double bars and blanks, later. Double vertical bars are a group with another sign. Braille spells each as two single ones, so the braille readers pair single bars as always, and `double_bars.rs` joins what is nested, and takes it apart again for the writers. A blank is an operator, `_`, in the class of the ellipsis, which also stands where an operand would. A question mark has no second form in the tree: where it stands says whether it is punctuation, as it does for the tilde.

Left scripts, later. These needed no node. A script on the left is printed before what it belongs to, with nothing on its own left, and that is what the tree has: `Scripts` with an empty base, and then the next item. TeX writes it so (`{}^{14}C`), and so do both braille codes. Only MathML puts the two in one element, `<mmultiscripts>`, and its reader and writer convert. `left.rs` says what can have scripts on its left, and the analysis reports a script with nothing after it to belong to, as it did before. Where a script could belong to either neighbour, braille does not say which, and the Nemeth reader reports it.

Things over and under in UEB, later. These fitted the node that Nemeth had brought. What differs is where the grouping goes. Nemeth counts the order of each modifier with more indicators (Rule 15.3), and UEB puts grouping indicators around the item and the first one (GTM 12.2). So neither code's way is in the tree, which says only what is over and under what.

Words in UEB, later. `Text` served as it was. The UEB reader finds words mostly by space, as the Nemeth reader does, with a rule that is shorter because UEB puts fewer spaces in mathematics. The two share the lists and not the code, since what explains a space differs. The tree keeps letters and never contractions, so contracted words, when they came, concerned only the UEB reader and writer: the writer gives each piece of a word a token that can still be written as its letters, once it is known whether grade 1 mode is in effect, and the reader looks for the listed forms before it looks for letters.

AsciiMath, later. The tree did not change. The reader can tell what is over a fraction line only afterwards, which the segments had to allow for: a bracket is first the group's and then the fraction's. One fault came to light in the source map, which took the nearest mapped text as the edge of a node, even where more of the node followed; so a cursor between two closing tags could leave a fraction that it was in.

Office Math, later. The tree did not change here either. Three parts of it say more than print does, and what they say is not kept: how far a sum or a function goes, that something is a box, and that the separators between one pair of delimiters divide what is there into parts. They are kept as signs like any others. The XML tokenizer and the pairing of delimiters, which had been the MathML reader's, moved out of it to be shared.
