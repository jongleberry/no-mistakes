# `test-correspondence`

Keep tests with their source module and within the source module's crate or package. The location check maps test names and directories to source paths. The subject check uses resolved dependencies and Rust syntax facts to verify that a test actually references its corresponding module.

## Why and when

Use this rule when test placement should keep the tests that exercise a module
with the code and build boundary that own it.

## What it catches

The location check reports tests without a matching source and can also report
sources without tests. The subject check reports tests that reference a
different module or only reference sources in another crate or package.

A Rust integration test can use a module declared inside a library macro
invocation, such as `expose! { pub mod count; }`. A reference to
`counter_kit::count::value()` leaves the subject uncertain because the macro
can change the declaration. A plain `pub mod count;` establishes ownership.

A Ruby spec can load its subject with `load "lib/basket.rb"`. RSpec searches
`spec`, then `lib`, then the configured app root for the exact filename and
uses the first match. Paths starting with `./` or `../` start at the app root,
so `load "../../lib/sibling.rb"` in `spec/lib/sibling_spec.rb` can fail even
when `lib/sibling.rb` exists. If the expected source exists but lookup fails,
the subject remains uncertain. If the expected source is absent, the check
reports the missing location once, even when the spec loads a gem file.
The check models RSpec's defaults. Extra `-I` paths in `.rspec` can change
which file Ruby finds after searching `spec` and `lib`.

A TypeScript test can exercise its source through a package entry point.
For example, `button.test.ts` can call `draw` from an index that re-exports
`renderButton` from `button.ts` as `draw`. Named and star re-exports can
span multiple files. Using only a sibling export or leaving `draw` unused
doesn't count. A read of a re-exported mutable binding counts for the file
that declares it, even when its value can change.

A module that re-exports a TypeScript `import X = …` alias does not declare
the underlying value. If the graph cannot trace that alias to its source,
the read stays unresolved, even when the module exports it under a new name.

If two star exports supply the same name and neither comes from the expected
source, the subject check still reports the mismatch. Even a conflict between
two external packages matters when a parent index also exports the expected
source under that name. The expected source is then only a possible match.

When two star exports supply a namespace, its member may come from another
file through a re-export. The check leaves the read unresolved. Unless another
read proves a match, the result is unanalyzable when the expected source
remains possible or the graph cannot list the candidates.

For Rust, Cargo's crate-root `tests/` directory contains integration tests.
A production module like `src/tests/format.rs` remains eligible for the
source-to-test check. A `tests/mod.rs` sidecar qualifies when its declaration
or file is gated by `cfg(test)`. Nested directories can help map identified
tests to their sources. Repositories with a different layout can
configure test-directory markers.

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

## Related rules

[`require-test-per-subdir`](require-test-per-subdir.md) checks test presence at
the directory level. [`vitest-test-correspondence`](vitest-test-correspondence.md)
retains the original Vitest configuration and findings.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/test-correspondence.md).

A Go test can name a function provided by several build variants in the same
package directory. A reference to that function counts for each candidate
source file. Sharing the directory alone does not count.
