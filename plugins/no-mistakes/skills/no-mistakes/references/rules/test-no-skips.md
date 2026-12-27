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

| Option         | Default  | Meaning                                                                                                                             |
| -------------- | -------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `allow`        | `[]`     | Permitted skip kinds: `ignore`, `skip`, `conditional`, `disabled`.                                                                  |
| `unanalyzable` | `advise` | Choose `advise`, `report` or `ignore` for unknown Swift, Python, PHP or JVM bases, unresolved Python marks and PHPUnit trait skips. |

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
pytest functions and plain test classes too. Unittest hooks are checked even
on shared bases or subclasses with no local tests. This includes asynchronous
setup and teardown on `IsolatedAsyncioTestCase`.

Nested pytest classes inherit outer marks. A group skip appears once at its
declaration. A same-file alias such as `offline = pytest.mark.skip` works
as a decorator or in `pytestmark`. Conflicting mark bindings and dynamic
`pytestmark` values produce an analysis gap. The last direct assignment to
`pytestmark` wins in each module or class. For example, assigning `[]` clears
a previous skip. The collector follows local subclasses of `unittest.TestCase`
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

The check does not simulate pytest fixture selection, individual parameter
marks, custom collection, unittest suite construction or PHPUnit requirement
attributes, hook attributes and dependency outcomes.

RSpec
groups can use `xdescribe` or `xcontext`. Examples include `it`, `example`,
`specify`, their `x` variants, `skip` and `pending`. Groups and examples accept
bare `:skip` and `:pending` metadata. A literal `true` or string assigned to
`skip:` or `pending:` on an example or group also counts. Lazy helpers like `let` and
`subject` do not establish a skip. Java and Kotlin JUnit classes
and tests use `@Disabled` for Jupiter or `@Ignore` for JUnit 4. Class checks include Jupiter
`@Nested` suites, inherited tests in the same file, `@TestFactory` and
`@TestTemplate`. Kotlin's `kotlin.test.Test` accepts either runner's disable
annotation, and `kotlin.test.Ignore` applies to either runner's tests.
A Jupiter disable on a JUnit 4 test alone leaves it enabled.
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
