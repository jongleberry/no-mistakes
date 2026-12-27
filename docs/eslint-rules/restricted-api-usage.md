# `no-mistakes/restricted-api-usage`

## Why

A runtime wrapper can make an otherwise valid library API unsafe. Ban selected
value imports before they become reachable, and optionally ban compile-time
type-only imports or explicitly named calls anywhere in the configured files.
This is an opt-in file-local rule with no built-in sources or API names. ESLint
and Oxlint use the same implementation.

## Forms covered

- Static `import` declarations (named, default, and namespace imports) and
  `import ns = require("...")`, plus declaration-level and inline `type` imports
  when `includeTypeImports: true`.
- Re-exports (`export { ... } from`, `export * from`, `export * as ns from`),
  plus type-only re-exports when `includeTypeImports: true`.
- Dynamic `import("...")` and CommonJS `require("...")` (including sequence
  callees such as `(0, require)("...")`) with static literal specifiers.
- Namespace bindings (`import * as ns from "..."`): static restricted member
  reads and destructured keys report the member; dynamic computed members report
  `unanalyzable`; passing a restricted namespace on or re-exporting it
  (`export { ns }`, `export default ns`, `helper(ns)`, `{ ...ns }`) asks for a
  static named import; importing the namespace and using only allowed members
  stays quiet.
- Sequence callees such as `(0, setInterval)(tick, 1000)` and `(0, pages)()`.
- Bare-importable Node.js built-ins match with or without the `node:` prefix in
  both directions (`child_process` and `node:child_process`), without treating
  packages or `node:`-only modules (`test` vs `node:test`) as aliases.

Some modules must not be depended on at all. An opt-in target can report every
static import declaration and `export ... from` of its source, including ones
that bind or use nothing, and can cover the source's subpaths. Re-exports count
because the rule already treats a re-export from a restricted source as a use of
it.

A test can forbid static dependencies while using a typed mock specifier.
With dynamic imports allowed for that target and type-only imports included via
`includeTypeImports`, both `import * as api from "pkg"` and
`import type { Type } from "pkg"` still report. The expression
`vi.mock(import("pkg"), () => ({}))` passes, as does `await import("pkg")`.
The exception applies to every dynamic import of the target in scope.

## Opt-in coverage

Each of these closes a way around a ban, and each is off by default because it
judges code a narrower ban accepts.

- **A family of packages.** An exact `source` lets a new package of a banned
  family pass. `sourcePattern` bans the family: `/^acorn(-|$)/` reports
  `import "acorn-walk"` and leaves `import "acorns"` alone.
- **Computed specifiers.** `await import(name)` can load any banned package.
  `reportComputedSpecifiers` reports it. `await import("./locales/en")` and a
  `const` string stay quiet, and are checked against the targets.
- **Type members.** Bindings and environment variables are often declared only
  in a type. `includeTypeMembers` reports `type Env = { LIMITER_SEARCH?: string }`
  under a `^LIMITER_` property pattern, and leaves `[name: string]: string` alone.

## Disallowed

```ts
import { paginateEntries as pages } from "@example/client";
import * as client from "@example/client";
pages();
(0, pages)();
client.paginateEntries();
export { client };
export { paginateEntries as exportedPages } from "@example/client";
export * from "@example/client";
const { paginateEntries: entries } = client;
const alias = client.paginateEntries;
await import("@example/client");
require("@example/client");
(0, setInterval)(tick, 1000);
other.paginateEntries();
paginateEntries();
```

## Allowed

```ts
import { ListEntriesCommand } from "@example/client";
import * as client from "@example/client";
import type { paginateEntries } from "@example/client";
function paginate(items: string[]) {
  return items;
}
paginate([]);
client.send(new ListEntriesCommand({ cursor }));
```

## Related rules

- [`no-banned-import-outside-allowed-paths`](no-banned-import-outside-allowed-paths.md)
  restricts reachable uses of exact capability names outside allowed paths.
- [`forbidden-member-chains`](forbidden-member-chains.md) restricts static access
  paths, including reads rather than only calls.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/restricted-api-usage.md)
