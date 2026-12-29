# `test-no-skips`

For JavaScript and TypeScript test files, enable the ESLint/Oxlint
`no-mistakes/test-no-skips` rule in explicit flat-config `files` globs.
It checks Vitest/Playwright modifiers and bound Vitest context `skip()` calls;
`allow` permits named exceptions such as `todo`. Same-file `.extend()` wrappers
stay bound; `testModules` names Playwright fixture modules whose exported
`test` should be checked. See
[the plugin options reference](../docs/eslint-plugin.md#test-no-skips).

For native test files (`.rs`, `.cs`, `.swift`, `.go`, `.py`, `.php`, `.rb`, `.java`, `.kt`, `.kts`), enable the opt-in
`test-no-skips` rule in `.no-mistakes.yml` and run
`no-mistakes check --root <root> --format json`:

```yaml
rules:
  - rule: test-no-skips
    scope: repository
    include:
      - "crates/**/tests/**/*.rs"
      - "go-service/**/*_test.go"
    options:
      allow:
        - conditional
```

## Options and defaults

Python follows imports through selected modules from the analysis root.
For example, `from django.test import TestCase as Case` makes `class Checks(Case)`
a unittest suite. A local class named `TestCase` alone does not.
Django’s `TestCase`, `SimpleTestCase`, `TransactionTestCase` and `LiveServerTestCase`
and their `API` counterparts in `rest_framework.test` are built in.

Include the base module alongside its subclasses. For other external frameworks,
set `options.pythonTestBases: [lab.support.Fixture]` on each applicable rule.
The default is `[]`. Use qualified names as exported, even for aliased imports.
Bare names fail configuration validation. Unknown bases retain the
`unanalyzable` policy.

| Option         | Default  | Meaning                                                                                                                                                       |
| -------------- | -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `allow`        | `[]`     | Permitted skip kinds: `ignore`, `skip`, `conditional`, `disabled`.                                                                                            |
| `unanalyzable` | `advise` | Choose `advise`, `report` or `ignore` for unknown Swift, Python, PHP or JVM bases, unresolved Python marks, competing or conditionally reassigned Python definitions, PHPUnit trait skips and uncertain RSpec metadata. |

`include` is required. Unparseable native files produce a structured
`incomplete` entry. An unreadable or unparseable Rust child module also makes
its parent incomplete, while skips proven from the parent's own attributes are
still reported; aliases depending on that child stay unresolved.

`allow: [conditional]` permits NUnit `Assume.That` and skips guarded by
`if` or `switch` in C#, Swift, and Go. Direct Go benchmark and fuzz skips
require `skip`, including skips in the fuzz callback.

Python recognizes pytest and unittest skips on test functions, methods and
classes, including `pytestmark`, `xfail`, `self.skipTest()`, `raise unittest.SkipTest`
and calls to `pytest.skip()` or `pytest.xfail()`. A missing dependency check with
`pytest.importorskip()` counts as conditional. A raised `SkipTest` counts in
module code, pytest functions and plain test classes too. The collector
inspects `setUpModule` and `tearDownModule`, and pytest setup and teardown
for modules, functions, classes and methods. Unittest hooks are checked even
on shared bases or subclasses with no local tests. This includes asynchronous
setup and teardown on `IsolatedAsyncioTestCase`.

Python also applies marks assigned after a definition. For example,
`test_b = pytest.mark.skip(test_a)` skips both names because they share
one function. The rule reports the mark once at the assignment. A stack
such as `pytest.mark.slow(pytest.mark.skip(test_a))` keeps the inner skip.
`unittest.skip("offline")(MyTests)` skips the class, while assigning the
same decorator to a second function name skips only the wrapper.
`pytest.mark.skipif(False, reason="offline")(test_a)` adds no skip.
A wrapper such as `test_a = decorate(test_a)` keeps the original body
just like `@decorate`. This includes a definition and wrapper in the same
`if` block and literal settings such as `retry(test_a, times=3)`.
In a chain such as `test_a = test_b = decorate(test_a)`, either target
order preserves the original body and flags the unknown alias. Wrapping
a pytest fixture does not turn it into a test.
Pytest collects a marked helper or eligible class under a test name. In
`helper = test_b = pytest.mark.skip(test_a)`, pytest still skips `test_b`
after `del test_a`. Runtime choices, calls taking several functions and
unknown wrappers assigned to another test name produce an analysis gap.
This includes tests passed by keyword or in a conditional expression.

A helper keeps its marks when it becomes a test. For example, after
`helper = pytest.mark.skip(helper)`, assigning `test_case = pytest.mark.slow(helper)`
reports the skip at the first assignment. An uncollected helper stays quiet.
A call such as `test_case = choose(first, second)` with local functions or
a mark applied to an imported function leaves the test body uncertain.
The rule reports a gap if that binding survives collection.
Apply the mark directly to the
definition or use one unconditional assignment. Use `unanalyzable` to
control how the rule reports unresolved assignments.

Nested pytest classes inherit outer marks. A local base can contribute marks,
test methods and hooks even if its name does not start with `Test`. Method
lookup respects overrides, including in unittest mixins. A subclass write hides an inherited
test, hook or nested class only when every path through the class body binds that name.
Competing definitions, dynamic replacements and conditional removal produce an analysis gap.
Rewrite the name as one unconditional definition, or delete the conditional write when the
inherited definition should run; move genuinely runtime-dependent behavior into that one test
or hook body. A group skip appears once at its
declaration. A same-file alias such as `offline = pytest.mark.skip` works
as a decorator or in `pytestmark`. Conflicting mark bindings and dynamic
`pytestmark` values produce an analysis gap. A conditional write inside
`if` or `try` can change an earlier value. When the final mark is uncertain
the rule reports an analysis gap. A later unconditional `pytestmark = []`
clears an earlier skip. The collector follows local subclasses of `unittest.TestCase`
and `IsolatedAsyncioTestCase`. It does not trace skips re-exported through
helper modules such as `from helpers import skip` or `from .helpers import disabled`.
A direct `__test__ = False` excludes a Python module or class. Pytest classes
that define `__init__` or `__new__` are excluded unless they inherit from `unittest.TestCase`.
Conditional decorators and guarded calls follow `allow: [conditional]`. This includes
the right side of a short-circuit expression in Python, Ruby and PHP.
PHPUnit discovery follows base classes across selected files and accepts public
`test*` methods and methods marked with `#[PHPUnit\Framework\Attributes\Test]`,
including imported aliases. Legacy `@test` comments are outside this scope.
These tests and their `setUp`, `setUpBeforeClass`, `tearDown` and
`tearDownAfterClass` hooks can call `markTestSkipped` or
`markTestIncomplete` through `$this`, `self`, `static` or `parent`.
A skip in a selected trait used directly by a PHPUnit class produces an
analysis gap because the consuming class may replace that method.

The check does not run pytest fixtures, per-parameter marks, empty parameter
policies, custom collection or selection filters. It does not expand unittest
suite loaders, cleanup callbacks or custom decorators. An expected failure
still executes. PHPUnit requirement attributes, attribute-based hooks, empty
providers and dependency outcomes are outside the check.

RSpec groups can use `xdescribe` or `xcontext`. A described `it`, `example` or
`specify` without a block is pending unless a block is forwarded. The rule
reports their `x` variants and direct `skip` and `pending` calls in examples
and hooks. A pending example with a block still runs.

Group and example metadata accepts `:skip`, `:pending` and truthy values such
as `skip: :offline` and `pending: 0`. False and nil leave the flag off.
Expressions, computed keys and hash expansion go through `unanalyzable`
when the final flags remain uncertain. RSpec filters (`if`, `unless`, focus
and exclusions), global configuration, shared example expansion and lazy
helpers are outside the check.

Java and Kotlin JUnit classes
and tests use `@Disabled` for Jupiter or `@Ignore` for JUnit 4. Class checks include Jupiter
`@Nested` suites, inherited tests in the same file, `@TestFactory` and
`@TestTemplate`. Kotlin's `kotlin.test.Test` accepts either runner's disable
annotation, and `kotlin.test.Ignore` applies to either runner's tests.
A Jupiter disable on a JUnit 4 test alone leaves it enabled.
The JVM check does not evaluate assumptions, runtime aborts, custom runners,
tag filters or composed annotations. Jupiter environment conditions, custom
execution conditions and non-JVM Kotlin runners are outside its scope.
When a skip depends on an unresolved Python, PHP or JVM base class, the
rule reports it as `unanalyzable`.

### Swift base classes

XCTest classes are found through their base classes, type aliases and
extensions in the selected Swift files, so include the files that declare the
base classes. If a base is not in them, or the files declare different types of
that name, the rule reports `target: "unanalyzable"` at the class and names the
base. It does this only in a file that imports `XCTest`, and only when a test
method or `setUp` has a skip that `allow` does not permit. Tests in
`extension XCTestCase` are not judged.

`options.unanalyzable` decides what that report is: `advise` (the default) keeps
`check` passing, `report` makes it a finding, and `ignore` drops it. A top-level
`unanalyzable` applies when the rule sets none. For a base class in another
package, review the class and disable the line with a reason.

## Effort

The rule runs at `max` using each language's real parser (`syn`,
`tree-sitter-c-sharp`, `tree-sitter-swift`, `tree-sitter-go`).

## Fix

Fix the underlying test failure and remove the skip, ignore, or disable
directive so CI runs the test. If a skip is intentionally deferred, allow only
that kind via `options.allow` or add a reasoned line suppression.

## Suppression

Use `no-mistakes-disable-line test-no-skips`,
`no-mistakes-disable-next-line test-no-skips`, or
`no-mistakes-disable-file test-no-skips` with a reason to suppress an
intentional skip.

## Counterexample

```yaml
# .no-mistakes.yml
rules:
  - rule: test-no-skips
    scope: repository
    include: ["tests/**/*.rs"]
```

```rust
// tests/response.rs
#[test]
#[ignore = "waiting on fixture"]
fn validates_response() {}
```

## Valid example

```yaml
# .no-mistakes.yml
rules:
  - rule: test-no-skips
    scope: repository
    include: ["tests/**/*.rs"]
```

```rust
// tests/response.rs
#[test]
fn validates_response() {
    assert_eq!(1 + 1, 2);
}
```
