# Release compile time

The release profile (fat LTO, a single code-generation unit) stays as it is because
it decides the speed of shipped binaries. Compile time is a property of the
code, so keep it low there.

## sqlparser visitors

sqlparser's `Visit::visit<V: Visitor>` is generated for every AST node and every
visitor type `V`. One `Statement::visit::<V>` instantiates thousands of
functions, and a single code-generation unit optimizes them in one thread. Each new
`impl Visitor` and each closure passed to `visit_expressions` therefore adds a
full copy of the walk.

Issue #5214: `no-mistakes-postgres-sql` grew from 416 s to 2878 s on the
`aarch64-apple-darwin` release runner (240 s to 737 s on Linux x64) between
2026-11-27 and 2026-12-01 as PostgreSQL rules added about 50 visitors and a
dozen closure walkers. Routing them through one shared visitor type brought the
crate back to a few minutes. The numbers are in the pull request that fixed it.

Rules for PostgreSQL crates:

- Walk with `VisitErased::visit_erased`, `VisitMutErased::visit_mut_erased`, or
  `VisitCaptured::visit_captured` (a visitor whose `Break` is not `()`), never
  `.visit(&mut visitor)`.
- Use `erased_visit_fn::{visit_expressions, visit_expressions_mut,
  visit_statements}` instead of the sqlparser functions of the same name.
- Keep implementing `sqlparser::ast::Visitor` or `VisitorMut` for the visitor
  itself; its hooks are cheap. Only the walk is shared.
- `no-direct-sqlparser-visit` enforces the first rule.

## Measuring

```sh
CARGO_BUILD_JOBS=4 cargo build --release -p no-mistakes-postgres-sql --timings
```

Compare `cargo-timing.html` unit durations before and after. The manual
`Native build timings` workflow reports the same numbers for darwin and Linux
without publishing.
