# `no-mistakes/restricted-api-usage`

## Why

A runtime wrapper can make an otherwise valid library API unsafe. Ban selected
value imports before they become reachable, and optionally ban explicitly named
calls anywhere in the configured files. This is an opt-in file-local rule with
no built-in sources or API names. ESLint and Oxlint use the same implementation.

Some modules must not be depended on at all. An opt-in target can report every
static import declaration and `export ... from` of its source, including ones
that bind or use nothing, and can cover the source's subpaths. Re-exports count
because the rule already treats a re-export from a restricted source as a use of
it.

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

## Options

```js
{
  'no-mistakes/restricted-api-usage': ['error', {
    includeTypeImports: false,
    targets: [{
      source: '@example/client',
      importedNamePattern: '^paginate[A-Z]',
      callNamePattern: '^paginate[A-Z]',
      message: 'Use an explicit send/continuation loop instead.'
    }]
  }]
}
```

- `includeTypeImports`: optional boolean, default `false`. When `true`,
  declaration-level and inline `type` imports, `import type ns = require("...")`,
  type-only re-exports (`export type { ... } from`, `export { type ... } from`,
  `export type * from`, `export type * as ns from`), and namespace references in
  TypeScript type positions (`ns.Member`, `typeof ns.member`, `(typeof ns)["member"]`,
  `typeof ns`, `export type { ns }`) are also checked against `targets`; non-literal
  indexed type accesses `(typeof ns)[Key]` stay quiet rather than emitting
  `unanalyzable`.
- `reportComputedSpecifiers`: optional boolean, default `false`, rule-level and
  independent of `targets`. Reports `computedSpecifier` on each `import()` and
  global `require()` whose specifier this file does not fully spell. A string, a
  template, a `+` concatenation and a `const` built from them are spelled, and
  are checked against `targets` like a literal. A `let`, `var`, parameter,
  import, member read, call, conditional, `||`/`??` choice, tagged template or
  `...spread` is not spelled. A `require` bound in the file is not the loader, so
  it is never reported. That includes `const require = createRequire(...)`.
  `require.call()`, `module.require()` and an alias such as `const load = require`
  are not recognized, with or without a literal specifier.
  Fix: write the specifier where it is loaded, for example one `import()` per
  known module.
- `targets`: restrictions; omitted means no restrictions. An empty array is invalid.
- `source`: exact module specifier for imports, re-exports, and dynamic loads.
  Exact bare-importable Node.js built-ins and built-in subpaths match with or
  without the `node:` prefix in both directions (`child_process` and
  `node:child_process`, `fs/promises` and `node:fs/promises`), while npm packages
  and subpaths (`process/browser`, `punycode/`) and `node:`-only built-ins (`test`
  vs `node:test`, `test/reporters` vs `node:test/reporters`, `sqlite` vs
  `node:sqlite`) stay distinct.
- `sourcePattern`: in place of `source` (a target sets at most one). A glob (`*`
  stays within one path segment, `**` crosses them) or a `/regex/`, tested
  against the specifier as written, so `node:` is not added or removed. It works
  wherever `source` does and needs `importedNamePattern`. A pattern that does not
  compile fails the rule when it loads. `@pgsql/*` covers every package of the
  scope; `/^acorn(-|$)/` covers `acorn` and `acorn-*`.
- `allImportDeclarations`: optional boolean, default `false`. Requires `source`
  or `sourcePattern`.
  Reports each static declaration that names the source, once, on the
  declaration: side-effect (`import "pkg"`), empty (`import {} from "pkg"`),
  namespace (used or not), default and named imports,
  `import x = require("pkg")`, and re-exports (`export * from`,
  `export * as ns from`, `export { a } from`, `export {} from`). A declaration
  that is type-only (`import type`, `export type`, or every specifier marked
  `type`) is reported only with `includeTypeImports: true`. Names restricted by
  the same declaration are not reported separately. Later uses of an imported
  binding, `require()` and `import()` report as they do without this option. The
  target still needs `importedNamePattern`; use `".*"` to restrict every name.
- `allowDynamicImports` defaults to `false` and requires `source` or `sourcePattern`.
  Set it on a target to allow all matching `import()` expressions, including
  ordinary runtime loads. Limit the configuration to test files if only tests
  need this exception. With `includeTypeImports: true`, the following target
  rejects static namespace and type-only imports while allowing
  `vi.mock(import("pkg"), () => ({}))`.

  ```json
  {
    "source": "pkg",
    "importedNamePattern": "^$",
    "allImportDeclarations": true,
    "allowDynamicImports": true
  }
  ```

  Other matching targets, `require()`, re-exports and the independent
  `reportComputedSpecifiers` check remain active.
- `includeSubpaths`: optional boolean, default `false`. Requires `source` or
  `sourcePattern`. The target also matches `name/...` for every check, for the
  `source` or for each name the pattern matches: `"pkg"` covers `"pkg/resource"`
  and not `"pkg-other"`.
- `importedNamePattern`: JavaScript regular expression for the original exported
  name, including `default`. `source` is optional. With `source`, only imports
  from that module match. Without it, a named value import from any module
  matches by its original name, so a rename still reports:
  `import { enqueueReviewAndWait as enqueueReview } from './enqueues.mts'`.
- Without `source`, `importedNamePattern` also matches namespace member reads,
  destructured namespace keys, and named re-exports from any module by the
  original exported name (`referenceNamePattern` matches the local alias
  instead); whole-module loads (`export * from`, `import()`, `require()`, and
  passing a namespace on) still require `source` or `sourcePattern`.
- Named value imports are findings even when unused or renamed. Named value
  re-exports match the original name. Matching namespace member reads and
  destructured keys report the access itself; direct imported calls also report.
- Wildcard and namespace re-exports, dynamic imports, and global `require`
  loads report any configured source by default because their export contents
  cannot be name-matched.
- `callNamePattern`: optional JavaScript regular expression for a direct callee
  name or static member property. This explicitly asserts a lexical restriction:
  it also reports unrelated imports, local functions, shadowed bindings, and
  receivers with the same name. It does not require `source` and is independent
  of the import selector. Omit it for an import-origin-only policy.
- `discardedResultOnly`: optional boolean, default `false`. Requires
  `callNamePattern`. When `true`, a `callNamePattern` match reports only when the
  call's result is discarded; capturing, returning, or passing the result on
  passes. It is independent of promise handling and does not change import,
  namespace, or strict-selector findings. Result use is judged per call:
  - Discarded: the call is an expression statement, the operand of `void`, a
    non-final operand of a comma sequence, or an `init` or `update` clause of a
    `for` statement. Value-passing wrappers are followed while the whole
    expression is discarded: `await`, `as T`, `satisfies T`, `<T>`
    assertions, `call()<T>` instantiations, optional calls (`call?.()`), a
    sequence's final operand, the right operand of `||`, `&&` and `??` (the left operand is a test, so
    `check(x) && other(x)` and `check(x) ?? fallback()` use `check`'s result,
    like `check(x) ? a() : b()`), and the
    branches (not the test) of `cond ? a() : b()`. `await call()` as a
    statement is discarded, because awaiting settles the promise but still
    drops its value.
  - Not discarded: `const x = await call()`, assignment, `return call()`, an
    arrow expression body, an argument, a conditional or `for` test, the final
    operand of a sequence that is used, and any other consumer. A member access
    on the call, including `call()?.length`, is a use of the result.
  - Promise chains count as used: `call().catch(f)`, `call().then(f)` and
    `call().finally(f)` pass even as statements, because the call's parent is
    a member access. Seeing through promise chains would change the semantics,
    so the option does not.

  Example with `callNamePattern: '^goto$'`:

  ```ts
  await page.goto("/guide"); // reports
  page.goto("/guide"); // reports
  void page.goto("/guide"); // reports
  fallback ?? page.goto("/guide"); // reports
  cond && page.goto("/guide"); // reports
  cond ? page.goto("/a") : page.goto("/b"); // reports both
  for (page.goto("/a"); ok; page.goto("/b")) {} // reports both

  const response = await page.goto("/guide"); // passes
  page.goto("/guide") ?? fallback; // passes
  !page.goto("/guide"); // passes
  return page.goto("/guide"); // passes
  page.goto("/guide").catch(report); // passes
  ```

- `message`: optional replacement diagnostic, which should explain the local
  reason and static rewrite. The default asks callers to use an allowed API.

- `referenceNamePattern`: optional regular expression for a bare identifier or
  static member property that is read without being called or constructed.
  `api.blockingWait`, `const f = blockingWait`, `blockingWait++`, and
  `typeof blockingWait` report. Calls and `new` — including sequence callees
  such as `(0, blockingWait)()` and `(0, api.blockingWait)()` (whereas a
  non-final sequence operand `(blockingWait, other)()` is still a value read) —
  bindings, parameters, destructure keys, and labels do not (use
  `callNamePattern` or `constructNamePattern` for invocations).
- A write is not a reference. Assignment targets stay silent, including
  `blockingWait = 1`, `api.blockingWait += 1`, the left side of
  `for (blockingWait of items)` or `for (blockingWait in items)`, pattern
  targets such as `[api.blockingWait] = queue`, and a target wrapped in an
  assertion, `(blockingWait as any) = 1`. The right-hand side, a default value,
  the object being assigned, and a computed key still report.
- TypeScript declaration slots and type-position names stay silent: interface,
  type-alias, enum, namespace, and type-parameter names; mapped-type parameters
  (`[blockingWait in "item"]`) and tuple labels (`[blockingWait: number]`);
  non-computed interface and type-literal property keys and method signatures;
  enum members; heritage and `implements` names; and annotations such as
  `const item: blockingWait`. A computed key that is an identifier
  (`[blockingWait]: number`, including inside a destructure) is a value read
  and reports. A literal computed key is not an identifier.
  An index-signature parameter (`[item: string]`) and a qualified namespace name
  (`namespace widgets.item {}`) are declarations, not reads. A local value
  export reads the local binding, so `export { item }` and
  `export { item as default }` match `item`. The exported alias is not a read,
  so `export { kept as item }` stays silent. Type-only exports
  (`export type { item }`, `export { type item }`) and re-exports
  (`export { item } from "./orders"`) are not local value reads.
- `declarationNamePattern`: optional regular expression for the name declared by a
  function, class, or variable declaration, such as `function enqueueItemAndWait() {}`.
- `propertyNamePattern`: optional regular expression for a literal object key or a
  class method or field definition (`{ blockingWait: true }`, `class Widget { blockingWait = 1 }`).
  Computed keys are unproven and do not report; destructuring patterns are not
  definitions.
- `includeTypeMembers`: optional boolean, default `false`. Requires
  `propertyNamePattern`. The target also matches the members of interfaces and
  type literals: optional, `readonly`, method, accessor, quoted, numeric and
  nested members, and a computed key only when it is a literal (`["name"]`).
  Index signatures, mapped types, call and construct signatures have no name.
  `includeTypeImports` is not needed.
- `destructureNamePattern`: optional regular expression for an object
  destructuring key. Shorthand, renamed, nested, and defaulted keys match in
  declarations, parameters, `for...of`, and assignment
  (`({ addAndWait } = queue)`, `for (const { waitUntilFinished } of jobs)`).
  The report is on the property.
- `destructureNamePattern` matches a static string key, including the computed
  form `['addAndWait']`. A non-literal computed key is unproven, and a rest
  element has no key. The option is separate so `propertyNamePattern` and
  `referenceNamePattern` keep ignoring destructuring and existing
  configurations report identically.
- `constructNamePattern`: optional regular expression for the callee name of
  `new Name(...)` or `new ns.Name(...)`.
- `constructArgumentCount`: optional non-negative integer. Requires
  `constructNamePattern` and reports only constructions with exactly that many
  arguments. A spread argument makes the arity unproven, so it does not match.

The strict selectors are lexical like `callNamePattern`: they ignore import origin
and shadowing, and are off unless configured. A configuration that does not set
them keeps the same findings. Identical messages on one node collapse to one
finding. Distinct messages on that node both report. Distinct nodes report
separately when they start at the same offset, as in
`paginateEntries().paginateEntries()`.

```js
{
  'no-mistakes/restricted-api-usage': ['error', {
    targets: [
      { referenceNamePattern: '^blockingWait$', message: 'Use the async variant.' },
      { declarationNamePattern: 'AndWait$' },
      { constructNamePattern: '^RateLimitedWorker$', constructArgumentCount: 0 }
    ]
  }]
}
```

Each target needs `importedNamePattern` (alone for any source, or with
`source`), or at least one of `callNamePattern` and the strict selectors
above, or several. Invalid regular expressions throw during rule
initialization. Expressions use JavaScript search semantics: use anchors
when a prefix or exact match matters.

Use the linter's file scope and ignores to narrow the policy and allow a contract
test. For example, an ESLint flat-config entry can set `files: ['backend/**/*.mts']`
and `ignores: ['backend/modules/client-contract.test.mts']` alongside the rule.
The named import, namespace call, ordinary command, ordinary `paginate()` helper,
and excluded contract-test cases then preserve the intended prevention policy.

- Import-origin calls (including sequence callees such as `(0, fn)()`) use lexical
  binding identity, so a parameter shadowing an import is allowed. Declaration-level
  and specifier-level type imports are ignored unless `includeTypeImports: true`.
- Namespace accesses accept static string keys, optional calls, sequence receivers
  such as `(0, ns).member`, and transparent TypeScript wrappers. Importing a
  namespace and using only allowed members stays quiet. Reads of restricted members
  report before aliasing, construction, `.call` / `.apply` forwarding, or tagged
  templates can hide the restricted API.
- Destructuring reports the matching key, including renamed, defaulted,
  `for...of`, and assignment patterns, and a static computed key. The local
  binding keeps that imported name, so a later call of the local is the same
  restricted import.
- Type-only re-exports are ignored unless `includeTypeImports: true`. Dynamic
  imports and global `require` loads (including `(0, require)("...")`) of a
  configured source ask for a static named import, including when a custom
  message is configured.
- Passing a restricted namespace on as a value (assigning to a variable or
  property, passing as an argument, returning, placing in an object/array,
  spreading `{ ...ns }`, or entering a multi-candidate expression) or
  re-exporting it (`export { ns }`, `export default ns`, `export = ns`) asks for
  a static named import before the original binding is hidden. A rest destructure
  copies the whole namespace and reports the rest element with the same static
  import rewrite.
- A plain assignment such as `const alias = ns.member` is not followed past that
  member, and nested namespace objects are not inspected. A dynamic member of a
  resolved namespace, `import name = require("pkg")`, or `require("pkg")` module is
  `unanalyzable` instead of a pass. A non-literal computed destructure key of that
  module, `const { [key]: value } = ns`, is the same unproven member. A static key,
  including a static computed key, `require("pkg").name`, and
  `const { name } = require("pkg")` are judged. Dynamic module specifiers stay
  unresolved unless `reportComputedSpecifiers` is set, which reports them.
- Import declarations remain findings even when matching calls are independently
  suppressed. A target matching both selectors reports a namespace call at its
  member access once.

## Fix

Replace the restricted import and call with the configured safe API. For a
pagination policy, use an explicit command/continuation loop. No automatic fix is
safe because the replacement's arguments and control flow depend on the library.

## Suppression

```ts
// no-mistakes-disable-next-line restricted-api-usage
import { paginateEntries } from "@example/client";
paginateEntries(); // no-mistakes-disable-line restricted-api-usage
```

Put `// no-mistakes-disable-file restricted-api-usage` before the first token to
suppress a whole file. Qualified `no-mistakes/restricted-api-usage` is also accepted.
Directive-looking strings do not suppress findings.

## Related rules

- [`no-banned-import-outside-allowed-paths`](no-banned-import-outside-allowed-paths.md)
  restricts reachable uses of exact capability names outside allowed paths.
- [`forbidden-member-chains`](forbidden-member-chains.md) restricts static access
  paths, including reads rather than only calls.
