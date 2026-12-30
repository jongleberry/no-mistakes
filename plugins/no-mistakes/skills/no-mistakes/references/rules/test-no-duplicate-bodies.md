# `test-no-duplicate-bodies`

Enable `test-no-duplicate-bodies` in `.no-mistakes.yml` and run
`no-mistakes check --root <root> --format json`.

```yaml
rules:
  - rule: test-no-duplicate-bodies
    scope: repository
    include:
      - "tests/**/*.{test,spec}.ts"
```

Named `bun:test` imports and default or named `node:test` imports are recognized.

## Bun

Bun tests registered with `test.if`, `test.skipIf`, `test.todoIf`,
`test.concurrent` or `test.serial` can repeat the same body as a plain test.
The check skips parameterized `test.each` cases because the rows supply
different inputs to one body.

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

Set the required rule-level `include` to the JavaScript, TypeScript, Rust
(`.rs`), C# (`.cs`), Swift (`.swift`), Go (`.go`), Python (`.py`), PHP, Ruby, Java,
and Kotlin test files to compare.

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
Apply the mark directly to the
definition or use one unconditional assignment. Use `unanalyzable` to
control how the rule reports unresolved assignments.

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
Use `exclude` to omit files from the comparison.

A full check requires each active literal include to match a visible test
relative to the repository or at least one selected project. Update or
remove a renamed path. Use a glob if the set can be empty. Rule and project
exclusions and skipped directories take precedence. Supplied subsets do
not establish that a file is missing.
Select the project root explicitly for a nested Git checkout so the check
uses its own inventory.
To include a single nested test from a repository-scoped rule, name the
exact path relative to the parent. The nested checkout must be visible to
the parent (listed by each enclosing Git checkout, or visited by the
ignore-aware walk in a non-Git workspace; ignored clones stay excluded). Broad
repository globs stay within the parent inventory.
Set `root` on an `analyzeProject` check report to evaluate visibility
from that directory, even when the batch root ignores it.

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

The rule recognizes globals and direct named imports from Vitest, Playwright,
`@jest/globals`, and `node:test`, plus the default `node:test` import. Indirect callbacks and parameterized
registrations such as `it.each` are skipped. The `unanalyzable` option governs unresolved Swift, Python and PHP bases, competing or conditionally reassigned Python definitions, and PHPUnit trait bodies. Rewrite a competing Python name as one unconditional definition, or delete the conditional write when the inherited definition should be compared; move runtime-dependent behavior into that one test body.

### Swift base classes

XCTest classes are found through their base classes, type aliases and
extensions in the selected Swift files, so include the files that declare the
base classes. If a base is not in them, or the files declare different types of
that name, the rule reports `target: "unanalyzable"` at the class and names the
base. It does this only in a file that imports `XCTest`, and only when the class
has a `test…` method without parameters. Tests in
`extension XCTestCase` are not judged.

`options.unanalyzable` decides what that report is: `advise` (the default) keeps
`check` passing, `report` makes it a finding, and `ignore` drops it. A top-level
`unanalyzable` applies when the rule sets none. For a base class in another
package, review the class and disable the line with a reason.

## Effort

The rule runs at `max` and uses the prepared JavaScript and TypeScript facts.

## Fix

Merge repeated cases or make each test assert a different behavior.

## Suppression

A `no-mistakes-disable-line test-no-duplicate-bodies` or
`no-mistakes-disable-next-line test-no-duplicate-bodies` comment with a reason
excludes that registration. Use `no-mistakes-disable-file test-no-duplicate-bodies`
when the whole file needs an exception. A suppression report lists the excluded test and one matching registration.

## Interaction with `duplication`

When `test-no-duplicate-bodies` reports the same
set of whole tests as [`duplication`](duplication.md), the duplicate-test finding normally
replaces the clone finding. An advisory duplicate-test finding can replace
only an advisory clone finding, and only when `baselineRatchet` is absent.

`duplication` keeps partial
clones, larger clones (such as clones that also cover shared setup), multi-test
clones, and clones where `test-no-duplicate-bodies` is disabled, suppressed for
a file or test, or does not report the group (for example, a consistently
renamed local variable).

## Counterexample

```yaml
# .no-mistakes.yml
rules:
  - rule: test-no-duplicate-bodies
    scope: repository
    include: ["tests/**/*.test.ts"]
```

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

```yaml
# .no-mistakes.yml
rules:
  - rule: test-no-duplicate-bodies
    scope: repository
    include: ["tests/**/*.test.ts"]
```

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
