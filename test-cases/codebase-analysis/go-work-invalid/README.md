# A `go.work` that cannot be parsed

The `use` block has no closing parenthesis. Go refuses every command from the
root, so a plan that selects a Go test has a warning with the error.
