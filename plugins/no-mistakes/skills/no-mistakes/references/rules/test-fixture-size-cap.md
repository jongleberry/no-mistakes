For `test-fixture-size-cap`, set `threshold` to cap literal `Array.from` lengths
and single-argument `Array` and `new Array` lengths in `scopes.tests` and
`scopes.helpers`. `eachCalls` defaults to `[]`. When it lists a callee, numeric
elements are cardinalities for scale or size tables. `eachTableMode` defaults
to `per-element`. Use `all-elements` to report once for a flat numeric array or
an array of all-numeric row tuples when it contains at least one numeric cell
and every cell is a non-exempt integer greater than the threshold. Holes are
skipped. Omitting `threshold` reports nothing. See the
rule reference.
