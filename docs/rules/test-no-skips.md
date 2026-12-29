<!-- cspell:ignore pytestmark skipif xfail rstest Skipf subtests xdescribe xcontext importorskip -->

# `test-no-skips`

Reports unconditional and conditional skip or disable directives in explicitly
selected native test files.

## Why and when

Skipped and ignored tests leave regressions silent in CI. Keeping skip
directives explicit and reviewed ensures disabled tests are either fixed or
removed rather than silently bypassed.

For JavaScript and TypeScript (Vitest and Playwright), use the file-local
ESLint/Oxlint plugin rule
[`no-mistakes/test-no-skips`](../eslint-rules/test-no-skips.md). This Rust
`check` rule covers Rust, C#, Swift, Go, Python, PHP, Ruby, Java, and Kotlin using each language's real parser
and only reports skips in files matched by the rule's required `include` globs.

For Rust, the declaring module determines where a selected file finds test
attributes. With `mod cases;`, a child of `cases.rs` such as `mod marker;`
lives under `cases/`. With `#[path = "cases.rs"] mod suite;`, Rust looks for
`marker.rs` or `marker/mod.rs` beside `cases.rs`. The rule follows that
declaration from the Cargo target so `self` and `super` keep their logical
meaning even when the filename differs from the module name.
A file mounted by multiple Cargo targets can inherit different aliases in
each, even across packages. A skip proven in any target appears once. If a
broken target or intermediate module hides the enclosing scope, the selected
file is incomplete only when an attribute needs that scope. A child module
that cannot be read or parsed also makes its parent incomplete. Independently
recognized tests still produce findings.

## What it catches

| Language | Parser                | Constructs                                                                                                                                                                                                                                                                                                                                                         |
| -------- | --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Rust     | `syn`                 | `#[ignore]`, `#[ignore = "..."]`, `#[cfg(any())]`, `#[cfg(false)]`, and `#[cfg_attr(..., ignore)]` on recognized test functions (`#[test]`, `#[tokio::test]`, `#[async_std::test]`, `#[actix_rt::test]`, `#[rstest]`), including direct and glob-re-exported aliases imported or re-exported in the same module or separate module files.                          |
| C#       | `tree-sitter-c-sharp` | xUnit `[Fact(Skip = ...)]` / `[Theory(Skip = ...)]` / data-attribute `Skip` (a literal `Skip = null` leaves the test enabled), NUnit `[Ignore]` / `[Explicit]` / `TestCase` `Ignore`, MSTest `[Ignore]`, and `Assert.Ignore` / `Assume.That` / `Assert.Inconclusive`, respecting `using` directives and type aliases.                                              |
| Swift    | `tree-sitter-swift`   | Swift Testing `@Test(.disabled(...))`, `@Suite(.enabled(if: ...))`, `@Test(.enabled(if: ...))`, and XCTest `XCTSkip` / `XCTSkipIf` / `XCTSkipUnless` inside test methods (rejecting unrelated member calls like `FakeSkipper.XCTSkip()`). The test class can inherit `XCTestCase` through another class or a type alias, and its methods can be in an `extension`. |
| Go       | `tree-sitter-go`      | `Skip`, `Skipf`, and `SkipNow` on `*testing.T`, `*testing.B`, and `*testing.F` parameters, including aliased imports, `Run` subtests, and `Fuzz` callbacks. Skips inside `if` or `switch` blocks are conditional.                                                                                                                                                  |

Python follows imports through selected modules from the analysis root.
For example, `from django.test import TestCase as Case` makes `class Checks(Case)`
a unittest suite. A local class named `TestCase` alone does not.
Django’s `TestCase`, `SimpleTestCase`, `TransactionTestCase` and `LiveServerTestCase`
and their `API` counterparts in `rest_framework.test` are built in.
Other frameworks can declare external bases through `pythonTestBases`.
A known test base keeps the suite under analysis even if another base is
unresolved. An advisory identifies the class with missing ancestry.
Inherited skip advisories point to the declaration so suppressions apply there.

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

Nested pytest classes inherit outer marks. A local base can contribute marks,
test methods and hooks even if its name does not start with `Test`. Method
lookup respects overrides, including in unittest mixins. A subclass write hides an inherited
test, hook or nested class only when every path through the class body binds that name.
Competing definitions, dynamic replacements and conditional removal produce an analysis gap.
A group skip appears once at its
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

Non-test helper functions and unrelated attributes or method names with the
same spelling are ignored. Unparseable files produce a structured `incomplete`
entry naming the file and parser reason.

A Swift test often inherits from a base class in another file, so the rule
reads all selected Swift files before it judges one. When the base is not in
them, for example because it comes from another package, nobody can say from the
code whether the class holds tests. The rule then names the class and its base
in an advisory, and only when a method that would be a test has a skip. It is an
advisory because a team cannot fix a base class that it does not own.

## Counterexample

```rust
#[test]
#[ignore = "waiting on fixture"]
fn validates_response() {}
```

## Valid example

```rust
#[test]
fn validates_response() {
    assert_eq!(1 + 1, 2);
}
```

Use `options.allow` (`ignore`, `skip`, `conditional`, `disabled`) only for
reviewed categories. The
[agent skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/test-no-skips.md)
covers configuration and suppression.
