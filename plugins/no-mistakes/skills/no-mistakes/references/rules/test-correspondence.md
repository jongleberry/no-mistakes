# `test-correspondence`

Keep tests with their source module and within the source module's crate or package. The location check maps test names and directories to source paths. The subject check uses resolved dependencies and Rust syntax facts to verify that a test actually references its corresponding module.

```yaml
version: 2
rules:
  - rule: test-correspondence
    scope: repository
    include: ["packages/ui/**"]
    options:
      language: typescript
  - rule: test-correspondence
    scope: repository
    include: ["crates/widget/**"]
    options:
      language: rust
      direction: test-to-source
```

## Why and when

Use this rule when test placement should keep the tests that exercise a module
with the code and build boundary that own it.

## What it catches

The location check reports tests without a matching source and can also report
sources without tests. The subject check reports tests that reference a
different module or only reference sources in another crate or package.

For TypeScript, call or read the corresponding source's export in the test.
The import can go through named, renamed or star re-exports. If multiple
star exports supply the same name, explicitly re-export the intended binding
or import it directly so the subject check can identify its source.

## Layouts

| Language | Default layouts |
| --- | --- |
| TypeScript and JavaScript | `foo.test.ts` and `foo.spec.ts` next to `foo.ts`, or under a mirrored `__tests__/` directory. The same suffixes apply to TS and JS module extensions. |
| Rust | Inline `#[cfg(test)] mod tests`, a declared `foo_tests.rs` sibling, a declared `foo/tests.rs` child, a test-gated `foo/tests/mod.rs` child, or a declared `foo/<scenario>_tests.rs` child. Crate-root `tests/` integration files receive the subject check. |
| Python | `test_foo.py` or `foo_test.py` beside the source or under `tests/`. |
| Go | `foo_test.go` beside `foo.go` in the same Go package. |
| Ruby | `foo_spec.rb` under `spec/`, or `foo_test.rb` or `test_foo.rb` beside the source or under `test/`. |
| PHP | `FooTest.php` beside the source or under `tests/`. |
| Java | `FooTest.java` or `FooTests.java` in `src/test/java/`, mirroring `src/main/java/`. |
| Kotlin | `FooTest.kt` or `FooTests.kt` in `src/test/kotlin`, `src/jvmTest/kotlin` or `src/commonTest/kotlin`, mirroring `src/main/kotlin`, `src/jvmMain/kotlin` or `src/commonMain/kotlin`. |
| Elixir | `foo_test.exs` under `test/`, mirroring `lib/`. |
| Dart | `foo_test.dart` under `test/`, mirroring `lib/`. |
| Swift | `FooTests.swift` or `FooTest.swift` in `Tests/<target>Tests/`, matching `Sources/<target>/`. |
| C# | `FooTests.cs` or `FooTest.cs` beside the source or under `tests/` or `Tests/`, including a matching `<project>.Tests` directory. |

A Rust scenario test counts toward its parent module. An inline module also
qualifies when its compound `cfg` predicate requires `test`. Cargo package manifests
identify crate boundaries and explicitly configured target paths. For implicit
edition-2015 binary and benchmark paths, the rule follows Cargo's fallback
order when conventional paths are missing or ambiguous.
A Rust directory named `tests` under `src/` can contain production modules.
A `tests/mod.rs` sidecar is recognized when the file or all its module
declaration paths require `cfg(test)`. A file with `#[test]` functions in a
nested `tests/` directory can also match when its module ancestry is unknown.
This includes declarations in `include!` fragments. Set `testDirectories` explicitly to
recognize a mirrored test directory at another depth.
Integration helpers such as `tests/common/mod.rs` belong to their integration entrypoints.
This also applies to modules declared by explicitly configured Cargo test targets.
A module loaded through `#[path]` can live outside the package directory when
the declaring crate owns that module unambiguously.
The Rust profile checks files with a unique owning Cargo package. Files without
an owner or with ambiguous ownership are skipped.
When an integration test names a module declared in a library macro invocation,
an unresolved subject is `unanalyzable`. Move the module declaration outside
the macro to make ownership explicit. The check does not expand macros.

Rust subject resolution understands direct module paths, named imports and
re-exports, root extern crate aliases, and common assertion macros. Imports in a
block apply within that block. Cargo target editions determine how Rust resolves
imports. Use a direct module path or named
import when a glob re-export hides the subject of an associated path. References to another package whose library
name is shared by multiple packages require an unambiguous path.

For a literal Ruby `load`, give the exact filename including its extension.
Use `./` or `../` to start at the configured app root. For other relative
names RSpec searches `spec`, then `lib`, then the app root. The first match
wins. Check `.rspec` for extra `-I` paths manually. The analyzer does not
read them. To load a sibling of the spec, use `require_relative`. If the expected
source is missing, fix the location finding first.

A Vitest test that calls `vi.importActual` or `vi.importMock` must also
have a static `import` of the subject; the dynamic call alone does not count.
The nearest `package.json` identifies TS/JS package
boundaries. For TS/JS files outside a package, the analysis root acts as the
package boundary.
In mirrored test directories, only names that match a test pattern count as
tests. Unmatched helpers are excluded from both directions and subject matching.

The other profiles use the configured package and project roots from
[language frontend settings](../docs/configuration/tests.md). For example, configure
`tests.python.packages` and `tests.go.modules` before applying the Python and Go
profiles. Configure SwiftPM packages through `tests.swift.packages` and .NET
solutions or projects through `tests.dotnet`. Go checks the package directory
inside the module. For .NET, a configured solution can contain production
and test projects. Test-project names such as `Library.Test` and
`Library.Tests` map to the `Library` production directory.

Explicitly configured .NET projects are included alongside configured solutions.
A test project maps to its configured production project through a
resolved `ProjectReference`. When multiple production projects are referenced,
the test project's name must identify a unique production project.

Enabling a language profile without its package or project roots is a
configuration error: the rule would otherwise report nothing for every file.
Files in a test directory whose names match no test pattern, such as
`conftest.py`, `Usings.cs`, or shared helpers, are neither tests nor sources.
An import of a support file supplies no subject evidence.
Python `__init__.py` files are excluded inside the package's test directories.
Other excluded bootstrap files include Ruby `spec_helper.rb`, Elixir
`test_helper.exs` and `mix.exs`, and Swift `Package.swift`.
C# subject matching uses type-name references from the .NET graph. A namespace
import alone supplies no subject evidence.

Kotlin subject matching recognizes calls, `::name` callable references, and
annotated or plain types, including types qualified with the file's own package.
A call resolves through an explicit import, the same package, or a star import,
in that order. When overloads in several files share a name, a call relates to
each of those files.
A local declaration hides a call only after the declaration. A navigation
receiver bound to a local value does not count as a classifier reference.
Function-type parameter labels declare nothing. A `when` subject binding takes
effect after its initializer and stays inside the expression.
Enum members are in scope throughout their enum body. A catch parameter
shadows a receiver within its catch clause.
Declarations in a `do` body are visible in the trailing `while` condition.
Private top-level functions bind within their file. Parameters of anonymous
functions, secondary constructors, and setters bind inside their declarations.
Ordinary primary constructor parameters bind during class initialization.
Property parameters also bind in members. Local and nested classes can shadow
unqualified types. Package-qualified types bypass local classifier bindings.
An aliased import binds its alias, leaving the original name available for
same-package lookup.

Java matches references in the declared namespace and resolves qualified
type and static-call references by their full names. When several configured
projects declare the same qualified name, the test's own project wins. PHP
matches same-namespace and fully qualified class construction, `extends`
clauses, static references, and PHPUnit mock and stub targets (literal class
names passed positionally or by parameter name to `$this->createMock`,
`$this->createStub`, `$this->createPartialMock`, and `$this->getMockBuilder` in
`PHPUnit\Framework\TestCase` subclasses), and prefers the test's own
application when two applications declare one class. Double-quoted mock
targets may contain literal namespace separators and escaped backslashes
(`\\`). Interpolation and other escapes are skipped. Go resolves unexported names within their
declared package, observes nested module boundaries, and requires the
expected source to share the test's package directory. A Go local binding
hides a name only after its declaration, including when the name is exported.
Running in the same package is not enough: the test must use a name of its
source. Uses in a `switch`, `range`, `for` condition, literal or channel send
count too, so an upgrade can end findings that a `baselineFile` still lists.
Remove the rows that `unused-allow-entry` then names.
Type parameters are in scope after the owning function or type name, including
within earlier constraints. A type-switch alias binds within its case bodies.
Generic receiver type parameters bind in their method. Blank identifiers supply
no declarations or references.
A select receive or range assignment using `=` can reference an existing package
variable. A parameter name in an interface method signature has scope only
within that signature. Python
import lookup uses the application’s
`sourceDirectories` alongside existing package-qualified modules, and a module
indexed in another package does not hide the application's own source root.

Frontend subject checks add correspondence-only references to the shared
dependency graph, using the existing per-language edge kinds. Other graph rules
that read those kinds, such as `forbidden-dependencies`, can see them. Enable a
frontend profile with the subject check only where that is acceptable, or
restrict it with `checks: [location]`.

A Rust integration test can put its assertions in a child module. When the
entry declares `mod arithmetic;` and that test module calls the package's
library, the target has a local subject. Declaring a helper that never
references production code does not satisfy the check.

## Valid example

`src/button.test.ts` sits next to `src/button.ts` and imports it.

```ts
// packages/ui/src/button.ts
export function renderButton(label: string) {
  return label;
}
// packages/ui/src/button.test.ts
import { renderButton } from "./button";
import { expect, test } from "vitest";

test("renders the label", () => {
  expect(renderButton("Save")).toContain("Save");
});
```

## Counterexample

`src/button.test.ts` imports `./card` and exercises the card. Even with a
`src/button.ts` file beside it, the subject check reports the test. A test whose
only resolved source lives in another package receives a finding that names
that package.

```ts
// packages/ui/src/button.ts
export const button = "Save";
// packages/ui/src/card.ts
export const card = "Summary";
// packages/ui/src/button.test.ts
import { card } from "./card";
import { expect, test } from "vitest";

test("shows the summary", () => {
  expect(card).toBe("Summary");
});
```

## Fix

Import and exercise the module named by the test. If the card is the intended
subject, rename the test to `card.test.ts` and move it into the card's package.
For a Rust sibling test, attach it to the source with `#[cfg(test)]` and
`#[path = "foo_tests.rs"] mod tests;`, then use the parent module from the test.

## Options and defaults

Configure each language and scope in a separate rule application. Use the
standard `include`, `exclude`, `projects`, and `scope` selectors to choose files.
A selected test can match a visible source in its package even when the source
is outside that rule application’s selection. The source-to-test direction
requires the test and source to be selected by the same application.

| Option | Meaning |
| --- | --- |
| `language` | `typescript` (default), `javascript` (same profile), or `rust`. Other profiles are `python`, `go`, `ruby`, `php`, `java`, `kotlin`, `elixir`, `dart`, `swift`, and `csharp`. |
| `testNamePatterns` | Replaces the profile's filename patterns. Each pattern has one `*` that captures a candidate source stem. Every matching pattern contributes candidates. |
| `testDirectories` | Replaces the profile's test-directory markers. Each matching marker contributes mirrored source candidates under the package and each `sourceDirectories` root. For Rust, only the implicit crate-root `tests` directory identifies tests by path alone. An explicit marker can match at any depth within the crate. |
| `sourceDirectories` | Replaces the profile's package-relative source roots for mirrored tests. |
| `stemSuffixesToStrip` | Tries source stems with each listed trailing qualifier removed. |
| `integrationDirectories` | Replaces the package-relative directories that get subject checking with a location exemption. |
| `inlineTestModules` | Replaces the Rust inline module names. The default is `[tests]`. |
| `direction` | `both` (default), `test-to-source`, or `source-to-test` for location. |
| `checks` | Chooses `location`, `subject`, or both. Both are enabled by default. |
| `baselineFile` | Analysis-root-relative JSON file of existing findings to suppress by file, check id, and target. |
| `unanalyzable` | Reports files with unavailable syntax facts, and a Rust `Cargo.toml` that cannot be parsed so its crate is not checked, by default. Set `advise` to show advisories or `ignore` for an intentionally unsupported input. |

[`vitest-test-correspondence`](vitest-test-correspondence.md) runs separately
with its own options and findings.

## Baseline

Use `baselineFile` when adopting the rule in an existing repository. The
versioned format stores a JSON object with `"version": 1` and an `"entries"`
array of `{ "file", "check", "target" }` objects (`"target"` may be `null` or
omitted when the finding has no target):

```json
{
  "version": 1,
  "entries": [
    {
      "file": "packages/ui/src/legacy.test.ts",
      "check": "test-location",
      "target": null
    }
  ]
}
```

Each `check` id belongs to one standard message (a custom `message` is shown
before the text and does not change the id):

| `check` | Standard message |
| --- | --- |
| `inline-subject` | inline test module must use its parent module |
| `test-subject` | test must use its corresponding source module |
| `foreign-subject` | test subject lives in another package; move the test to `<package>` |
| `subject-parse-failure` | could not analyze test subject: `<reason>` |
| `test-location` | test has no corresponding source in its expected location |
| `source-location` | source has no corresponding test; add one, for example `<path>` |
| `manifest-parse-failure` | could not parse Cargo.toml, so its crate is not checked |
| `source-parse-failure` | could not parse Rust test correspondence source |

For Java and Kotlin, the example of `source-location` is in the test directory
of the same source set, such as `src/jvmTest/kotlin` for `src/jvmMain/kotlin`.

The `subject-parse-failure`, `manifest-parse-failure`, and `source-parse-failure`
findings carry the target `unanalyzable`, and matching compares targets exactly,
so their rows need `"target": "unanalyzable"`. Keying rows by `check`
instead of message text keeps existing baselines valid when diagnostic wording
or a rule's custom `message` changes. Legacy JSON arrays of
`[file, message, target]` triples remain accepted for compatibility. Each row
suppresses one finding across all scopes that share the file. The key tolerates
line edits and leaves added findings visible. Remove rows as the corresponding
tests are fixed.

A row that no longer matches a finding is reported as an `unused-allow-entry`
diagnostic where the JSON row starts, including when several rows share a line.
A stale row could otherwise suppress a new finding with the same file,
check id, and target. Every rule application that names the baseline can consume its rows,
so a row counts as used when any of them reports the finding. A row for an existing file stays
silent when no application checks it, including
when a layout filter excludes it or its analysis is unavailable. No row is
reported when an application failed, because that application could not consume
it. A completed check can still audit its rows when a different check cannot
analyze the file. A row with a standard diagnostic for a disabled check or
direction stays silent until an application checks that kind of finding. This
includes subject parse errors when only location checks run. Rows for deleted
files can still be reported as unused.
Policy follows
[`reportUnusedAllowEntries`](../docs/configuration/suppressions.md#allow-entry-hygiene):
advisory by default, failing with `report`, omitted with `ignore`. When several
`test-correspondence` applications share one `baselineFile`, unused rows in that
file follow the strictest `reportUnusedAllowEntries` policy among the
applications referencing it (`report` > `advise` > `ignore`). Unused rows are
omitted only when every application referencing that file sets `ignore`. Use
separate `baselineFile` paths when different applications need independent
policies:

```yaml
version: 2
rules:
  - rule: test-correspondence
    scope: repository
    include: ["packages/ui/**"]
    reportUnusedAllowEntries: advise
    options:
      language: typescript
      baselineFile: .test-correspondence-shared.json
  - rule: test-correspondence
    scope: repository
    include: ["crates/widget/**"]
    reportUnusedAllowEntries: report
    options:
      language: rust
      baselineFile: .test-correspondence-shared.json
  - rule: test-correspondence
    scope: repository
    include: ["packages/legacy/**"]
    reportUnusedAllowEntries: ignore
    options:
      language: typescript
      baselineFile: .test-correspondence-legacy.json
```

In this example, unused rows in `.test-correspondence-shared.json` follow
`report` and fail `check`, even though the `packages/ui/**` application sets
`advise`. Unused rows in `.test-correspondence-legacy.json` keep that
application's `ignore` policy and are omitted.

This repository enables both checks for Rust and TS/JS tests in the configured
scopes. The `test-to-source` direction checks existing and new tests. AST
analysis compares the repository baseline with the change's base commit and
rejects any added entries.

## Suppression

Findings are about a whole file and are on its line 1. Use
`// no-mistakes-disable-file test-correspondence` at the top of that file for an
intentional exception.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

`require-test-per-subdir` checks test presence at
the directory level. [`vitest-test-correspondence`](vitest-test-correspondence.md)
retains the original Vitest configuration and findings.
