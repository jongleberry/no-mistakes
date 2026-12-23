# `no-mistakes string-literals`

Some facts about a program live in its strings: a translation key passed through
a constant, a prop or a lookup table never appears at the call that reads it.
Matching quotes over source text cannot tell a literal from a comment or from a
word inside a sentence. This query returns the values the parser sees, so a tool
can decide what each one means.

Module specifiers, directives and type-only positions are left out. A position
the query does not recognize is reported: a caller can ignore an extra value but
cannot notice a missing one.

A `.js` file that contains JSX is not read: it is listed in `incompleteFiles` with
`parse-error`. Give the file the `.jsx` or `.tsx` extension.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/string-literals.md)
