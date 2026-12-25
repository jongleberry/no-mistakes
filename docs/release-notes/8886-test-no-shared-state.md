---
section: checks
---

### `test-no-shared-state` reads named suites and the order of a write

The ESLint rule [`test-no-shared-state`](../eslint-rules/test-no-shared-state.md)
can report more and less than before.

- **New findings.** It now reads the tests in a suite that is passed by name, as in
  `describe("cart", cartSuite)`. It skipped them before, so a test there that changes
  a module variable is a new finding when no hook resets the variable, or when the
  suite is concurrent. Hooks inside the named suite count as resets. Reset the
  variable in `beforeEach`, or declare it in the test. The
  [named-suite](../../test-cases/eslint-snippets/fixture/test-no-shared-state/resets/named-suite.test.ts)
  and [named-suite-hooks](../../test-cases/eslint-snippets/fixture/test-no-shared-state/resets/named-suite-hooks.test.ts)
  examples show the reported and the quiet forms.
- **Order of a write.** It no longer reports `list.push(1)` when the only shared
  assignment can run after that call, such as `list.push(1); list = shared`, and the
  hook assigns a new value, such as `[]` or `new Cart()`. A write that can run first
  still reports: one earlier in the test, one later in the same loop body, or one in a
  callback. So
  does a call in a helper, such as `const add = () => list.push(1)`, because the helper
  can be called after the write. A write on the other branch of `if` / `else`, or in a
  `switch` case that cannot fall through, does not report. Neither does a write in
  `catch` after the call in `try`, but a write in `try` still reports a call in
  `catch`, which can run after it. The
  [write-order](../../test-cases/eslint-snippets/fixture/test-no-shared-state/resets/write-order.test.ts)
  and [uncertain-order](../../test-cases/eslint-snippets/fixture/test-no-shared-state/resets/uncertain-order.test.ts)
  examples show each case beside its opposite. Where the rule cannot tell the order, or
  meets a use of the test function that it does not know, the finding stays: see the
  [unread-uses](../../test-cases/eslint-snippets/fixture/test-no-shared-state/resets/unread-uses.test.ts)
  example.
- **A reset in each suite.** It no longer reports `count += 1` when each suite that
  uses `count` assigns it in its own `beforeEach`. Before, one suite had to hold every
  use. A suite or test passed by name counts where it is registered, so a hook in the
  suite around each registration covers it. The
  [outer-suite-hooks](../../test-cases/eslint-snippets/fixture/test-no-shared-state/resets/outer-suite-hooks.test.ts)
  example shows this beside a registration without the hook.
- **The finding can move to the call.** When two inline suites each reset `list` in
  their own `beforeEach`, a test with `list = shared; list.push(1)` was reported on the
  assignment. It is now reported on the push, because that changes the shared array.
  Move a suppression comment from the assignment to the call, or assign
  `structuredClone(shared)`. The
  [later-write](../../test-cases/eslint-snippets/fixture/test-no-shared-state/resets/later-write.test.ts)
  example shows this, and the order of a write after `new Cart()`.
