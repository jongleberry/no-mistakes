---
section: checks
---

### `playwright-test-flow` follows rest-parameter helpers and common test statements

[`playwright-test-flow`](../rules/playwright-test-flow.md) now follows helpers
that forward an identifier rest parameter (`...args`) to another call, and
lowers `Promise.all([...])`, inline callbacks that do not capture a tracked
fixture (such as `page.route` handlers), simple `const` array and object
destructuring, `for…of` loops over non-empty literal arrays, and `try`/`finally`
without `catch`. Tests that used those forms previously stopped as `incomplete`
and can now report their navigation, assertion, and action findings.

When a test callback still contains a statement or expression that cannot be
lowered, the `incomplete` entry now names that construct and its line instead
of reporting only the line of the test. A helper or spread that cannot be
resolved, and a `Promise.all([...])` that both navigates and clears a pending
navigation, remain `incomplete`. The
[saved example](../../test-cases/check-runner/playwright-test-flow/common-statements)
shows each case.
