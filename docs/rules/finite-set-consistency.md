# `finite-set-consistency`

Compares named finite string sets extracted from source files, structured
config, docs, and file paths.

## Why and when

Use this rule when two explicit inventories must remain synchronized without
maintaining a private script or a hand-reviewed diff.

## What it catches

It extracts configured finite string sets and reports missing, stale, empty, or
non-static members according to the selected comparison mode.

## A single field can define the inventory

For `type Ticket = { state: 'new' | 'ready'; urgency: 'high' | 'low' }`,
selecting `state` compares only `new` and `ready`. Adding `done` to that field
without updating the registry produces a finding. Changing `urgency` has no
effect. The same comparison works for a required field on an interface.
A registry of strings can also check `state: 'new' | 'ready' | null` when
`ignoreNull` is enabled. By default that field is unanalyzable. Optional
fields are also unanalyzable by default.

When presence is independent of the allowed values, `ignoreUndefined`
compares `state?: 'new' | 'ready' | undefined` with the same two strings.
It also works for the elements of `states?: ('new' | 'ready')[]` through
`states.[]`. Adding `'done'` to either declaration causes a mismatch.
A missing declaration, a broad string, an unresolved member or a union
without any strings remains unanalyzable. Null still requires `ignoreNull`.

For `Metadata & { state: 'new' | 'ready' }`, only one member may declare
`state`. Two definitions could narrow the set, even if one looks complete.
For a union of issues and notes, `variant: {property: kind, value: issue}`
selects just the issue branch. A missing or ambiguous tag stops the comparison.
For `{ tickets: { state: 'new' | 'ready' }[] }`, `tickets.[].state` selects
the element field. Each selection detects an extra `done` in the selected
field without collecting values from other branches.
The same path works for built-in `Array<T>` and `ReadonlyArray<T>`. A local
or imported type with either name can describe a different shape.

For `type Row = Meta & { state: 'new' | 'ready' }`, the rule can compare
`state` when `Meta` comes from a named relative import such as
`import type { Meta } from './meta.mts'` and the direct export is
`export type Meta = { id: string }`. A second `state`, even an optional
one, could narrow the union. An unreadable file, a re-export or an open
index signature also leaves the comparison unproven.

## Valid example

Two configured `STATUS` arrays containing the same static values pass an
`equal-set` comparison.

```ts
// src/left.ts
export const STATUS = ['open', 'closed'] as const;

// src/right.ts
export const STATUS = ['open', 'closed'] as const;
```

## Counterexample

```ts
// src/left.ts
export const STATUS = ['open', 'closed'] as const;

// src/right.ts
export const STATUS = ['open'] as const;
```

## TypeScript registry completeness

A registry can contain only valid values and still omit a public member.
For example, a palette with `type Pigment = 'ochre' | 'indigo' | 'primer'`
and a private `primer` needs both remaining pigments. A registry with
`{ a: 'ochre', b: 'indigo' }` passes. Replacing `indigo` with `jade`
reveals both an omission and a stale value. The findings point to the
declarations that lack the respective members.

The TypeScript extractors read the named declaration from the syntax tree.
Same-file module-level `const` string literals and non-generic type aliases are
followed when they resolve to static values. Imported names, mutable or
ambient bindings, generic or cyclic aliases, computed properties, spreads and
other nonliteral members leave the inventory uncertain, so the check reports
their locations as unanalyzable and skips comparisons that depend on either
incomplete set. For example, if the
registry is built by an imported function, the check cannot tell which pigments
are missing: `pick({ a: 'ochre' })` can return fewer keys than it is given. It
reads the literal in the call only when a function in the same file shows that
the argument comes back unchanged. In the array below it cannot tell that `archived` is a member, so it
says so instead of reporting `archived` as missing or passing:

```ts
import { ARCHIVED } from './shared';
export const STATUS = ['open', 'closed', ARCHIVED] as const;
```

For example, a channel list can include a web client that cannot create content
through OAuth. Both aliases below select only `api` and `mcp`, so either can
be compared with the list of OAuth channels.

```ts
const channels = ["api", "mcp", "web"] as const;
type Channel = (typeof channels)[number];
type Picked = Extract<Channel, "api" | "mcp">;
type Left = Exclude<Channel, "web">;
```

`Extract` keeps shared members and `Exclude` removes them. The rule needs
both sets even when the utilities are nested. For example,
`Extract<Channel, string>` leaves the comparison unanalyzable because
`string` does not list its members.

For `const X = { a: ['oak', 'ash'] } as const`, the array extractor can
compare the list at `X.a` directly. The two record property extractors still
expect strings and cannot flatten a nested list. A computed registry key can replace a previous entry,
so an unknown key also prevents comparison of the entries' properties.

An SQL enum is found by name, quoted or not. If multiple schema-qualified
enums share that name without an unqualified declaration, the check asks for
the schema instead of picking one. An enum with a placeholder among its
labels or conflicting declarations of the same name is unanalyzable. Comparing
only the known labels could report a missing value that the enum already has.

## Related rules

[`pnpm-release-age-policy`](pnpm-release-age-policy.md) uses policy-specific
cross-file consistency; [`structured-config-policy`](structured-config-policy.md)
checks individual config shapes.

The following block is an extended reference of extractor kinds. The Options
example above is the one Valid and Counterexample execute.

Supported set kinds are `ts-literal-union`, `ts-const-object-values`, `ts-string-union`, `ts-const-object-keys`,
`ts-const-object-property`, `ts-array-literal`, `ts-const-array-property`,
`ts-call-first-string-argument`, `yaml-sequence`,
`yaml-string-selector`, `markdown-table-code-cells`, `sql-enum`, and
`path-regex-capture`.

`yaml-string-selector` collects terminal YAML strings at a dot-separated
selector. Bare mapping-key segments select keys, numeric segments select a
sequence index, and `[]` traverses every sequence member. For example,
`rules.[].options.permanentPackages.[].name` collects every package name from
every matching rule option. Use a bracketed JSON string segment for a literal
mapping key that would otherwise be structural: `["a.b"]` selects a key with a
dot, `["[]"]` selects a key named `[]`, and `["0"]` selects a numeric-string
key. JSON escapes work inside bracketed segments, such as `["a\\\"b"]`.

A missing selector, invalid selector syntax, invalid traversal, or non-string
terminal value extracts no values. Pair required selectors with `minSize: 1`
so a renamed YAML path fails closed.

`markdown-table-code-cells` collects inline-code values from table body cells
only; inline code in table headers is descriptive metadata rather than a set
member.

`path-regex-capture` matches visible lexical path entries from the request
inventory: regular files, file-target symlinks, directory-target symlinks
(including hidden layouts such as `.claude/skills/<name>` →
`.agents/skills/<name>/`), and broken tracked or visible links. It compares
the git/discovery path string and does not follow the link or require a
regular-file target. Graph and source discovery still use readable file
targets only, so those views stay unchanged.

`stripPrefix` and `excludePrefix` post-process a raw extraction and are
kind-agnostic, like `minSize`. `stripPrefix` drops any value that does not
carry the configured prefix and strips the prefix from the ones that do;
`excludePrefix` then drops any value (stripped or not) that still carries its
prefix. Both default to empty, which is a no-op, and `minSize` is enforced
after the transform. Use them to compare one inventory's subset against
another inventory that does not share its path convention — for example,
`pnpm-workspace.yaml`'s `packages` sequence lists every workspace in the
repository, while `backend/package.json`'s `workspaces` array lists only
`backend`'s direct members, some of them via a `../` escape into a sibling
package owned by a different rule. `stripPrefix: "backend/"` narrows the
first set to `backend`'s own subpackages with their shared prefix removed,
and `excludePrefix: "../"` narrows the second to the members it declares
directly, so an `equal-set` comparison checks only the overlap the two files
are actually meant to agree on. `backend/package.json` is plain JSON rather
than YAML; `yaml-string-selector` and `yaml-sequence` parse `.json` files
directly as JSON (supporting keys longer than YAML's 1,024-character simple-key
limit), so no separate JSON selector kind is needed.

`ts-call-first-string-argument` extracts the first argument from every matching
call in the configured file. The argument must be a quoted string or an
expression-free template literal. `target` is an exact syntactic callee name,
such as `ai_agents.upsertJobScheduler`; identifier and one-level static member
calls are supported. Calls on local or parameter receivers are included, while
function and method declarations are not calls and are excluded. Calls through
aliases, optional properties, interpolated templates, and other dynamic
expressions are not inferred. Static computed properties and multi-hop member
calls such as `api["register"](...)` or `api.jobs.register(...)` can be extracted
when they match the configured target.

This extractor is fail-closed: a configured target with no matching calls, or
a matching call whose first argument is not a static string, produces a
finding. This prevents a renamed API or dynamic scheduler ID from silently
making the extracted set empty. Duplicate call values are treated as one set
member, as with the other finite-set extractors.

Comparison modes:

- `equal-set` is the default and requires both sets to contain the same values.
- `glob-coverage` requires every left value to be matched by at least one glob
  string from the right set.
- `mention` requires every left value to appear in the right extracted mention
  set, such as markdown table code cells.

Counterexample: a TypeScript union includes `"settings"` but no matching route
file exists, a workspace YAML allowlist names a package missing from a TS
registry, a registry package is not covered by any dependabot glob, a package
is missing from a markdown policy table, a scheduler registration is missing
from its registry, or two `path-regex-capture` sets both extract nothing and
would pass `equal-set` without `minSize: 1`. Likewise, a
`yaml-string-selector` that no longer reaches `permanentPackages` silently
extracts no values unless it has `minSize: 1`.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/finite-set-consistency.md).
