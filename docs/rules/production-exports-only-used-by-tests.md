# `production-exports-only-used-by-tests`

## Why and when

Reports production exports whose known symbol consumers are exclusively configured
tests or test helpers. This catches production APIs retained only to support tests:
move test setup into helpers or test the public production behavior instead.
Exports with no consumers are ignored; this is not an unused-export check.

Next.js consumes App Router generators even when only tests import them directly.
For example, a route handler can export `generateStaticParams`, a sitemap can
export `generateSitemaps` and an image module can export `generateImageMetadata`.
Removing those exports would prevent Next.js from discovering them.
Next.js skips subtrees under `_`-prefixed folders in `app/` or `src/app/`.
Exports in `app/_tools/sitemap.ts`, for example, receive no route exemption.

A literal `import("./format")` in a configured test can only add a test
consumer. When tests also import `format` by name, an unknown selection
from that test load cannot hide a production use. The load alone does
not prove which sibling exports the test reads. A production loader with
an unknown selection still prevents a verdict.

A missing module leaves its consumers unknown. Declaring a generated module
gives the importer a specific generation diagnostic and preserves the
configured uncertainty policy. A resolved module still undergoes normal
export checks. A computed dynamic `import()` or `require()` that cannot be
resolved to static targets keeps its uncertainty and names the dynamic
specifier expression instead of suggesting `generatedModules`. Isolated
`vi.mock(import(...), ...)` factories (without import options) that only
return literals, `vi.fn(...)` calls, or plain bindings destructured from a
top-level `vi.hoisted(...)` object literal are proven not to load the mocked
module.

## What it catches

Covers TypeScript/JavaScript module exports and, when configured `productionRoots`
contain native sources, resolved public declarations in Rust (module-level `pub`,
`pub(crate)`, `pub(super)`, and `pub(in ...)` items), C# (namespace-scoped `public`
and `internal` types), and Swift (top-level `open`, `public`, `package`, and
`internal` declarations). Native analysis requires project manifests (`Cargo.toml`,
`.csproj`, `Package.swift`) to establish crate, project, and target boundaries,
tracks language visibility, re-exports, and entrypoints, and fails closed through
the configured `unanalyzable` policy on syntax errors, missing manifests, or dynamic
reflection/macro boundaries. Rust local enum globs such as `use self::Mode::*`
can shadow outer declarations. A variant gated by `#[cfg(test)]` shadows only
in test code. A conditional variant leaves a production use of the outer
name possible and prevents proving a test-only use of that name. Other
variants still shadow normally. A `cfg_attr` that only adds a derive, lint or
serialization attribute leaves the enum and its variants available. For example,
`#[cfg_attr(feature = "serde", derive(Serialize))]` keeps the glob readable,
while `#[cfg_attr(feature = "lite", cfg(test))]` can remove its enum.

Selecting this rule alone keeps the import paths through directories that
other configured rules explicitly include. For example, a test can import a
fixture that re-exports a production symbol under an alias. Losing that fixture
would hide the test use. A missing module still leaves the import unresolved.

A consumer counts only when it names the declaration:
a local, parameter or member that shares an export's name, an argument label, code
in an inactive `#if` branch, and a test-runner function (`#[test]`) in a production
file do not hide an export that only tests use. A configured test file that no
manifest owns is reported as unanalyzable instead of being skipped.

In Rust, a type parameter can hide a module imported by a glob. In
`fn run<crop: Default>()`, the call `crop::default()` uses the parameter.
It cannot keep an unrelated `crop::default` module function in production.
The same applies to an implementation or a trait with a default method.
A call through the module outside the generic item still counts.

A literal `require("./config.cjs")` or a loader created with `createRequire(import.meta.url)`
counts as a consumer of the selected properties. Passing the whole module on
can expose every runtime export. A computed path still leaves the target unknown.

`import.meta.glob` counts too, because a router that loads `./pages/*.ts` is the
production user of those pages. With `{ import: "title" }` it uses only `title`,
so a test-only export beside it is still reported. When production has a glob that
cannot be read and may load the file, removing the export could break production,
so the rule says that it cannot judge the export instead. The
[saved examples](../../test-cases/rules/production-exports-only-used-by-tests/fixture/import-meta-glob)
show each case.

Counterexample: `packages/api/src/link.mts` exports `createLinkPost`, but only
`packages/api/tests/link.test.mts` imports it. The rule reports that export.
Likewise, `getRequestClientInfo` or `createFlowProducer` imported only by a configured
test helper is reported. A production import of a different export from the same
file does not establish production use of the reported symbol.

## Counterexample

```ts
// packages/api/src/link.mts
export const createLinkPost = () => "link";

// packages/api/tests/link.test.mts
import { createLinkPost } from "../src/link.mjs";
createLinkPost();
```

## Valid example

Compliant example: a production module statically imports `createLinkPost`, whether
or not tests also import it. Named aliases and static re-exports preserve the
symbol relationship; a barrel alone does not establish production consumption.
Default exports participate, and type-only references follow the rules in
[Type-only references](../../plugins/no-mistakes/skills/no-mistakes/references/rules/production-exports-only-used-by-tests.md#type-only-references). A static named import
counts as a consumer even when its local binding is unused.

A TypeScript constant and type alias can share an exported name. If production
reads only the value of `Status` and tests alone use `Status` as an annotation,
the rule reports the alias. A barrel can rename both to `State` without changing
that result. A production annotation using `State` keeps the alias in use,
while `typeof State` refers to the value. The same distinction applies to
namespace members. Both `type T = S.Status` and `type T = import("./status.mts").Status`
use the alias. An expression like `const current = S.Status` reads the constant.
An import of `Status` from another module counts only for that module.

```ts
// packages/api/src/link.mts
export const createLinkPost = () => "link";

// packages/api/src/handler.mts
import { createLinkPost } from "./link.mjs";
createLinkPost();

// packages/api/tests/link.test.mts
import { createLinkPost } from "../src/link.mjs";
createLinkPost();
```

## Related rules

Use [`unique-exports`](unique-exports.md) for export-name uniqueness and
[`forbidden-dependencies`](forbidden-dependencies.md) for module boundary policy.
This rule concerns per-symbol consumer classification across configured scopes.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/production-exports-only-used-by-tests.md).
