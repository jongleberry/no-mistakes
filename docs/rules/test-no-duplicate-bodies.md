<!-- cspell:ignore xexample xspecify -->

# `test-no-duplicate-bodies`

Reports repeated JavaScript, TypeScript, Rust, C#, Swift, Go, Python, PHP, Ruby, Java, and Kotlin test bodies
within the configured scope.

Python follows imports through selected modules from the analysis root.
For example, `from django.test import TestCase as Case` makes `class Checks(Case)`
a unittest suite. A local class named `TestCase` alone does not.
Django’s `TestCase`, `SimpleTestCase`, `TransactionTestCase` and `LiveServerTestCase`
and their `API` counterparts in `rest_framework.test` are built in.
Other frameworks can declare external bases through `pythonTestBases`.
A known test base keeps the suite under analysis even if another base is
unresolved. An advisory identifies the class with missing ancestry.
An inherited method shares a suite with each subclass that collects it,
even when the method and subclass are in different files.

Python compares pytest functions and test methods in `Test*` or unittest
classes, excluding parametrized tests and modules or classes with `__test__ = False`.
It follows local subclasses of `unittest.TestCase` and `IsolatedAsyncioTestCase`.
Pytest classes with `__init__` or `__new__` are excluded unless they inherit
from a unittest base. PHP compares public PHPUnit `test*`
and `#[Test]` methods without parameters and follows base classes across selected files.
Ruby compares RSpec example blocks, including `example`, `xexample` and
`xspecify`, and checks statement prefixes within each suite. Java and Kotlin
compare JUnit `@Test`, `@TestFactory` and `@TestTemplate` bodies, excluding
repeated and parameterized cases.

A Python assignment such as `test_a = pytest.mark.skip(test_a)` keeps
the original body in the comparison. Assigning that mark to a second
name does not create a second source body. Assigned parametrization,
like `test_a = pytest.mark.parametrize("n", [1])(test_a)`, excludes it.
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

A helper keeps its parametrization when it becomes a test. For example,
after `helper = pytest.mark.parametrize("n", [1])(helper)`, the rule excludes
`test_case = pytest.mark.slow(helper)` from duplicate comparisons.
A call such as `test_case = choose(first, second)` with local functions or
a mark applied to an imported function leaves the test body uncertain.
The rule reports a gap if that binding survives collection.

Nested pytest classes inherit outer parametrization. Local Python bases
contribute parametrization, constructors, collection flags and methods even
when the base is not collected directly. Overrides replace inherited methods only when every
path through the subclass body binds the name; otherwise the competing definitions produce an
analysis gap. Several subclasses sharing one method do not duplicate its source body. Each level must pass
the same collection checks, so an excluded parent hides its descendants.
When an unresolved Python or PHP base leaves comparable methods out, the
rule reports one analysis gap per class even without a skip. This includes
unresolved Laravel bases and pytest mixins outside the selected modules.
Selected PHPUnit
traits used directly by a test class get one gap per trait with comparable
bodies because method selection can change at the use site.

Native test files (`.rs`, `.cs`, `.swift`, `.go`) are parsed with `syn`,
`tree-sitter-c-sharp`, `tree-sitter-swift`, and `tree-sitter-go` respectively.
Only recognized test functions (Rust `#[test]`, C# `[Fact]`/`[Test]`/`[TestMethod]`,
Swift `@Test`/XCTest `test*`, Go `Test*(t *testing.T)`) are compared;
parameterized tests and non-test helper functions are skipped. Malformed native
files produce a structured `incomplete` entry.

An XCTest class can inherit `XCTestCase` through another class or a type alias
in the selected files, and its tests can be in an `extension`. When the base is
not in those files, the rule cannot tell if the class holds tests. It leaves
them out of the comparison and says so in an advisory that names the class and
its base.

A full check reports a configuration error when a literal include names a
missing test in the active scope. For example, after a rename, an include
of `spec/old.test.js` would silently lose coverage. A pattern such as
`spec/*.test.js` can intentionally match no files. Excluded and skipped
files remain outside the comparison. A partial file list cannot establish
that a file is missing.
An explicitly selected project inside a nested Git checkout uses that
checkout’s inventory for both validation and comparison.
A repository-relative literal can select one file in a nested checkout
when each enclosing checkout lists the next one, or when a non-Git workspace's
ignore-aware walk visits the nested checkout directory. An ignored local clone
cannot satisfy a repository literal.
In an `analyzeProject` batch, each check report uses its own root to
determine visibility, just as a standalone check does.
Other files in that checkout stay outside repository globs. A file selected
only this way contributes suppression directives only for this rule.

## Bun

Bun tests registered with `test.if`, `test.skipIf`, `test.todoIf`,
`test.concurrent` or `test.serial` can repeat the same body as a plain test.
The check skips parameterized `test.each` cases because the rows supply
different inputs to one body.

## Why and when

Two different titles can give the impression that a suite covers two
behaviors even when both tests run the same code.

## What it catches

The rule compares inline `it` and `test` callback bodies within and across
files. It ignores titles, comments, formatting whitespace, and optional
statement-ending semicolons. It also compares siblings in the same `describe`
or `test.describe`, including Node’s `suite` alias and Playwright’s parallel and
serial suites, for strict prefixes of complete statements. Node’s `test.todo`
and `it.todo` registrations are included when they have inline callbacks.

For imports from `bun:test`, the rule compares the inline callback in the
second argument, including when a timeout or options object follows it.

For imports from `node:test` and `@playwright/test`, the rule compares the
inline function in the second argument even when a third argument is present.
It compares an inline third argument when the second argument is an
object literal or a local `const` bound directly to one. For example,
`const options = {};` lets the rule compare `test("east", options, () => shared())`.
Node also accepts `null`, the global `undefined` and `void` expressions in place
of options, so the rule compares the third argument in those cases too.
It skips `test("north", northCallback, () => ignored())` because a function
in the second slot makes the runner ignore the third. For individual tests,
the rule skips ambiguous values such as imported options and factory calls.
For suites with those values, it still checks tests inside the inline third
argument. It skips those nested tests when the second argument names a
function declaration or a local `const` initialized with a function. It also
recognizes methods and inline function properties on a local `const` object
when the property name is static. In a `for…of` loop, an array literal
containing only inline functions also identifies the loop variable as a
callback. The rule does not track later property assignments.

Playwright chains such as `test.fail.only` and `test.describe.parallel.only`
are supported. The rule skips `test.skip.only` and tests nested inside
`test.describe.fail` because Playwright exposes neither chain.

Each finding lists the tests and their source locations. Advisory baselines
track the normalized group, so moving a test within its file does not create
a new baseline site.

When `test-no-duplicate-bodies` reports the same
set of whole tests as [`duplication`](duplication.md), the duplicate-test finding normally
replaces the clone finding. An advisory duplicate-test finding can replace
only an advisory clone finding, and only when `baselineRatchet` is absent.

`duplication` keeps partial clones,
larger clones (including shared setup), multi-test clones, and clones where
`test-no-duplicate-bodies` is disabled, suppressed for a file or test, or does
not report the group.

## Counterexample

```ts
// tests/tickets.test.ts
test("lists open tickets", () => {
  expect(listTickets("open")).toHaveLength(2);
});
test("lists closed tickets", () => {
  expect(listTickets("open")).toHaveLength(2);
});
```

## Valid example

```ts
// tests/tickets.test.ts
test("lists open tickets", () => {
  expect(listTickets("open")).toHaveLength(2);
});
test("lists closed tickets", () => {
  expect(listTickets("closed")).toHaveLength(2);
});
```

Differences in literal arguments are significant. The rule compares source
bodies and has no knowledge of test setup or runtime state.

The [agent skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/test-no-duplicate-bodies.md) covers configuration and intentional repetitions.
