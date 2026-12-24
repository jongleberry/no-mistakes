# go-exported-names

Exported names that only a syntax tree finds: `ErrB` after a call in a grouped
`var` block, and `Max`, the second name of one `var`. `first.go` uses `ErrA`,
which the line-based reader finds too. `field.go` has a field also called `Max`.
`correspondence.yml` adds a `test-correspondence` rule, which must not change
what `dependents` lists.
