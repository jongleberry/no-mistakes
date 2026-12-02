# Release compile time

The release profile stays as it is because
it decides the speed of shipped binaries. Compile time is a property of the
code, so keep it low there.

## sqlparser visitors

sqlparser's `Visit::visit<V: Visitor>` is generated for every AST node and every
visitor type `V`. One `Statement::visit::<V>` instantiates thousands of
functions that the release build optimizes. Each new
`impl Visitor` and each closure passed to `visit_expressions` therefore adds a
full copy of the walk.

The wrappers route callers through shared visitor types to limit release
code generation. See [#5214](https://github.com/jongleberry/no-mistakes/issues/5214).

Rules for PostgreSQL crates:

- Walk with `VisitErased::visit_erased`, `VisitMutErased::visit_mut_erased`, or
  `VisitCaptured::visit_captured` (a visitor whose `Break` is not `()`), never
  `.visit(&mut visitor)`.
- Use `erased_visit_fn::{visit_expressions, visit_expressions_mut,
  visit_statements}` for closure walks. Use a named import or qualify the call
  with `erased_visit_fn`. An inner import of the same name or a glob in that
  scope can shadow an outer binding. Qualify the call or import the shared
  walker within that scope.
- Keep implementing `sqlparser::ast::Visitor` or `VisitorMut` for the visitor
  itself. Clippy's `missing_trait_methods` lint requires each shared wrapper
  to implement every hook, including new hooks from sqlparser upgrades.
- `no-direct-sqlparser-visit` checks visitor calls and closure walkers.

## Measuring

```sh
CARGO_BUILD_JOBS=4 cargo build --release -p no-mistakes-postgres-sql --timings
```

Compare `cargo-timing.html` unit durations before and after. The manual
`Native build timings` workflow reports the same numbers for darwin and Linux
without publishing.
