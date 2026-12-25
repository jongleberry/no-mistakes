---
section: test-plans
---

### Cargo plans follow more imports, and uncertain ones leave no test out

[Cargo test plans](../cli/tests-plan.md) can now select more tests:

- A glob import such as `pub use unix::*;` keeps the tests of a module that it
  brings in, when the file declares a module of that name under a `cfg`.
- Named and glob imports in an `include!`d file are followed, also through a
  glob import of the including module and by their bare name in that module.
- A test that only a glob, a conditional import or a re-export leads to no
  longer stands in for other tests. When a binary of its package uses the
  changed file, the package's other integration tests are selected too.
