---
section: test-plans
---

### Cargo plans follow more imports, and uncertain ones leave no test out

[Cargo test plans](../cli/tests-plan.md) can now select more tests:

- A glob import such as `pub use unix::*;` keeps the tests of a module that it
  brings in, when the file declares a module of that name under a `cfg`.
- Named and glob imports in an `include!`d file are followed.
- A test that only a glob, a conditional import or a re-export leads to no
  longer stands in for other tests. The tests that run a binary of its package
  are selected too, and so are those of another package that compiles the
  changed file.
