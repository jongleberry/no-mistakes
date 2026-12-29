# `no-mistakes string-literals`

Some facts about a program live in its strings: a translation key passed through
a constant, a prop or a lookup table never appears at the call that reads it.
Matching quotes over source text cannot tell a literal from a comment or from a
word inside a sentence. This query returns the values the parser sees, so a tool
can decide what each one means.

The query skips directives, type-only positions and recognized specifiers in
imports, exports and `require()` calls. It includes strings passed to
`require.resolve()`. A position the query does not recognize is reported.
A caller can ignore an extra value but cannot notice a missing one.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/string-literals.md)
