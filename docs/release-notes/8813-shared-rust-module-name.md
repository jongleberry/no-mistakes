---
section: breaking
---

### A shared Rust module name no longer links two packages by itself

`dependencies` and `dependents` no longer draw a `rust-use` edge between two
packages only because a module name repeats. A file's own module name counts for
nothing in another package, and a module below a written one is reached only for
an `impl` of a type the file imports, so `Vec::new()` reaches no `new` there.
A method whose `impl` is for an imported type now links, whatever its file is
called.

Where a name can be neither linked nor ruled out, as with a method called on
the result of a function, there is no edge and the report says so with a new
`unplaced-rust-name` diagnostic. `tests impact` and the other graph test plans
still follow it, and `dead-exports` and `call-sites` still count it.
`forbidden-dependencies` reports a forbidden file behind such a name as
unanalyzable, so `check` can fail where it passed. `tests plan cargo` never
drew these edges and is unchanged. Go and Python name edges are unchanged.

- Read `diagnostics` in `dependencies` and `dependents` before treating a Rust
  file as unrelated.
- For a new `cannot verify` finding, import the type or write the full path, or
  set `options.unanalyzable` to `advise` or `ignore`.

See [Names that repeat](../graph-edges.md#names-that-repeat).
