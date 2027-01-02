# `finite-set-consistency`

Compares named finite string sets extracted from source files, structured
config, docs, and file paths.

## Why and when

Use this rule when two explicit inventories must remain synchronized without
maintaining a private script or a hand-reviewed diff.

## What it catches

It extracts configured finite string sets and reports missing, stale, empty, or
non-static members according to the selected comparison mode.

## Options and defaults

`sets` entries require `name` and `kind` plus that extractor's documented
fields (`file`, `target`, `key`, `pattern`, `property`, `variant`, `ignoreNull`, `ignoreUndefined`, `minSize`,
`stripPrefix`, `excludeValues`, or `excludePrefix`). `comparisons` entries require `left` and
`right` and default `mode` to `equal-set`. Optional `message` replaces the
generated finding text. Supported modes are documented below.

Config loading rejects unknown keys in `sets` and `comparisons` entries.

```yaml
rules:
  - rule: finite-set-consistency
    scope: repository
    options:
      sets:
        - name: left
          file: src/left.ts
          kind: ts-array-literal
          target: STATUS
        - name: right
          file: src/right.ts
          kind: ts-array-literal
          target: STATUS
      comparisons:
        - left: left
          right: right
```

Empty or missing set `name` / `kind` and comparison `left` / `right` fields are
configuration errors before extraction, including at low effort. So are a
comparison `mode` that is not listed below, and a `left` or `right` that names
no set. At max effort an unrecognized set `kind` is one too. Malformed
configured YAML is a hard error at either effort and cannot be hidden by
`unanalyzable: ignore`. YAML sets in one invocation share the source session
parse even when different selectors or workflow rules read the same source text.

## Compare a string union with a registry

Use this configuration with a top-level type alias in `palette.ts` and a
top-level `const colors` object in `swatches.ts`. Both may be exported.
Object keys are immaterial. Values must be quoted string literals.

```yaml
version: 2
rules:
  - rule: finite-set-consistency
    scope: repository
    options:
      sets:
        - name: pigments
          kind: ts-literal-union
          file: palette.ts
          target: Pigment
          excludeValues: [primer]
        - name: swatches
          kind: ts-const-object-values
          file: swatches.ts
          target: colors
      comparisons:
        - { left: pigments, right: swatches, mode: equal-set }
```

Use max effort. Both extractors require `file` and `target`. Set
`excludeValues` on the set that owns an exception. Exact, case-sensitive
matches are removed after prefix transforms and before `minSize`. Excluding
a member only from the union makes it stale if it appears in the registry.
Add missing values, remove stale ones, and replace computed keys, spreads
or dynamic values with literal entries. An unresolved declaration or unsupported
member is unanalyzable. The default `report` fails the check. Set
`options.unanalyzable: advise` to surface it as an advisory. Even with
`ignore`, incomplete sets cannot establish a comparison or a minimum size.
A missing source file still makes the check incomplete. Restore the file or
correct the configured path. Other objects and local bindings do not contribute.

## Select one property

```yaml
rules:
  - name: Ticket states
    rule: finite-set-consistency
    scope: repository
    options:
      sets:
        - name: states
          kind: ts-literal-union
          file: types.mts
          target: Ticket
          property: state
        - name: expected
          kind: ts-literal-union
          file: types.mts
          target: State
      comparisons:
        - {left: states, right: expected}
```

Use identifier fields on a module-level object alias or simple
interface. Omit `property` to read a whole alias. The following selectors
apply only to `ts-literal-union` with a property.

- For `state: 'new' | 'ready' | null`, set `ignoreNull: true` to compare
  only the two strings. The default rejects null. Write at least one inline
  string literal. Broad strings and unresolved members fail.
- Set `ignoreUndefined: true` on an individual set to allow optional fields
  along its property path and skip explicit `undefined`. The default is
  `false`. Use `property: state` for `state?: 'new' | 'ready' | undefined`
  or `property: "states.[]"` for `states?: ('new' | 'ready')[]`.
  Each field must be declared and at least one string literal must remain.
  Add `ignoreNull: true` separately for nullable string unions. Variant
  tags must still be required.
- For `Metadata & { state: 'new' | 'ready' }`, use `property: state`.
  Declare the field on one side only. Define non-generic `Metadata` locally
  or use a named relative import with the explicit TypeScript extension.
  The rule checks direct exports of object type aliases
  and simple interfaces, including local aliases to those declarations.
  Inherited or merged interfaces, mapped or generic types, re-exports,
  index signatures and unresolved imports remain unanalyzable.
- For a tagged union, add `variant: {property: kind, value: issue}` beside
  `property: state`. Give every branch a required single string literal
  tag and make exactly one match. Without a selector the union is unanalyzable.
- For `{ tickets: { state: 'new' | 'ready' }[] }`, use
  `property: "tickets.[].state"`. Separate identifiers with dots and
  write one `[]` step per array dimension.
  This covers `T[]`, `readonly T[]`, `Array<T>` and `ReadonlyArray<T>`. Rename
  any local or imported type that shadows a built-in array type.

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

## Analysis

### Effort

`max` is the default and preserves every extractor, including TypeScript,
SQL-enum, and Markdown extraction. `low` evaluates only the declarative data
extractors `yaml-sequence`, `yaml-string-selector`, and `path-regex-capture`.
Their values still receive the configured `stripPrefix` and `excludePrefix`
transforms, `minSize` checks, and comparison modes.

### Unanalyzable inputs

At low effort, the other documented extractor kinds are unavailable:
`ts-literal-union`, `ts-const-object-values`, `ts-string-union`, `ts-const-object-keys`, `ts-const-object-property`,
`ts-array-literal`, `ts-const-array-property`,
`ts-call-first-string-argument`, `markdown-table-code-cells`, and `sql-enum`.
Each named unsupported set, including an unrecognized kind, produces one
residual diagnostic under `options.unanalyzable` (`report`, `advise`, or
`ignore`). The extractor does not run and `minSize` is not applied to its
unavailable values, so an unsupported empty set cannot create a misleading
minimum-size finding.

Any comparison that uses an unsupported set is skipped, even when its residual
is ignored or suppressed. Suppression hides the residual; it does not make an
unknown set usable as comparison data. Comparisons between supported sets
continue to run, and definite mismatches remain findings under all three
policies. Supported extractor configuration and input errors, unreadable
configured sources, and empty call targets remain hard errors.

For example, low can compare a YAML package list with names captured from
configured route paths while reporting an unanalyzable residual for a
TypeScript union in the same rule application. Use the default or
`effort: max` to analyze the union and other unsupported kinds, or rewrite the
set as one of the supported declarative forms. No partner check is required.

Low's definite findings are a subset of max's definite findings for the same
application. With `unanalyzable: report`, total diagnostic counts can be higher
at low: a compatible TypeScript union passes at max but reports one uncertainty
at low. `advise` keeps that uncertainty non-failing; `ignore` omits it. Neither
policy treats the unsupported extraction as a proven set.

```yaml
rules:
  - rule: finite-set-consistency
    scope: repository
    options:
      effort: low
      unanalyzable: advise
      sets:
        - name: routeFiles
          kind: path-regex-capture
          pattern: "^src/routes/(?<value>[^/]+)\\.ts$"
          minSize: 1
```

## Related rules

[`pnpm-release-age-policy`](pnpm-release-age-policy.md) uses policy-specific
cross-file consistency; `structured-config-policy`
checks individual config shapes.

The following block is an extended reference of extractor kinds. The Options
example above is the one Valid and Counterexample execute.

```yaml
rules:
  - rule: finite-set-consistency
    scope: repository
    options:
      sets:
        - name: routeType
          file: src/routes/types.ts
          kind: ts-string-union
          target: RouteName
        - name: routeFiles
          kind: path-regex-capture
          pattern: "^src/routes/(?<value>[^/]+)\\.ts$"
          minSize: 1
        - name: workspaceExcludes
          file: pnpm-workspace.yaml
          kind: yaml-sequence
          key: minimumReleaseAgeExclude
        - name: dependabotGlobs
          file: .github/dependabot.yml
          kind: yaml-sequence
          key: updates.0.cooldown.exclude
        - name: permanentPackages
          file: .no-mistakes.yml
          kind: yaml-string-selector
          key: rules.[].options.permanentPackages.[].name
        - name: workspaceYamlBackendPackages
          file: pnpm-workspace.yaml
          kind: yaml-sequence
          key: packages
          stripPrefix: "backend/"
          minSize: 1
        - name: packageJsonWorkspaces
          file: backend/package.json
          kind: yaml-string-selector
          key: workspaces.[]
          excludePrefix: "../"
          minSize: 1
        - name: schedulerIds
          file: backend/queues/ai-agents/enqueues/schedules.mts
          kind: ts-call-first-string-argument
          target: ai_agents.upsertJobScheduler
        - name: scheduledJobRegistryIds
          file: backend/api/v1/mq/scheduled-jobs-ai-agents.mts
          kind: ts-const-array-property
          target: AI_AGENTS_SCHEDULED_JOBS
          property: id
      comparisons:
        - left: routeType
          right: routeFiles
        - left: workspaceExcludes
          right: dependabotGlobs
          mode: glob-coverage
        - left: workspaceYamlBackendPackages
          right: packageJsonWorkspaces
        - left: schedulerIds
          right: scheduledJobRegistryIds
```

Supported set kinds are `ts-literal-union`, `ts-const-object-values`, `ts-string-union`, `ts-const-object-keys`,
`ts-const-object-property`, `ts-array-literal`, `ts-const-array-property`,
`ts-call-first-string-argument`, `yaml-sequence`,
`yaml-string-selector`, `markdown-table-code-cells`, `sql-enum`, and
`path-regex-capture`.

The `ts-*` kinds, except `ts-call-first-string-argument`, read the declaration
named by `target` from the parsed file:

| Kind | Declaration | Members |
| --- | --- | --- |
| `ts-literal-union` | module-level type alias | every union member |
| `ts-literal-union` with `property: state` | module-level object type alias or interface | the identifier field `state` (required by default) |
| `ts-string-union` | type alias | string members; `null`, `undefined` and other non-string literals are ignored |
| `ts-const-object-values` | module-level `const` object | every value |
| `ts-const-object-keys` | `const` object | every key, with shorthand properties and methods |
| `ts-const-object-property` | `const` object of objects | `property` of each entry that has it |
| `ts-array-literal` | `const` array | top-level arrays ignore non-string literals; nested arrays accept only string literals or templates without `${}` |
| `ts-const-array-property` | `const` array of objects | `property` of each entry that has it |

`Object.freeze(...)`, `as const`, `satisfies` and parentheses are read through.
A template literal without `${}` counts as a string, except in
`ts-literal-union` and `ts-const-object-values`: there it is `unanalyzable`, so
write a quoted string. `ts-literal-union`, `ts-const-object-values` and
`ts-array-literal` with a `property` or dotted `target` require a module-level
declaration. Other declaration kinds can use one inside a namespace or
function when the module has none.

A literal in a helper call is read when the helper proves that it returns the
argument: a module-level function or `const` arrow in the same file whose only
statement returns that parameter, as in
`const defineRoutes = <T,>(routes: T) => routes`. Any other helper is a call
whose result the file does not state. That includes an imported or library
helper, such as `z.object({ ... })`, one with more statements, and one that is
`async`. A declaration inside a function or namespace does not use helpers. Put
the literal in its own `const`, pass that to the helper, and point `target` at
it:

```ts
const routes = { open: 1, closed: 2 };
export const ROUTES = defineRoutes(routes);
```

Only TypeScript and JavaScript files are read. A set in another file, such as
`.vue`, is unanalyzable; move the declaration to a `.ts` file. JSX needs a
`.jsx` or `.tsx` file: in `.js` it does not parse, and the check is incomplete.

Anything the declaration does not spell out is unanalyzable, at its own line,
and follows `options.unanalyzable`: an imported name, a mutable (`let`/`var`)
or ambient (`declare const`) binding, a duplicate declaration, a cyclic
reference, a generic type alias, a spread, a computed key, a getter for
`property`, any other call, a conditional, `${}` in a template, or an open part
such as `(string & {})`. Same-file module-level `const` bindings that resolve
to a string literal (including chains and helper-returned literals) are followed
by `ts-array-literal`, `ts-const-array-property`, and
`ts-const-object-property`; `ts-const-object-values` still requires quoted
string literals. Same-file module-level non-generic type aliases are followed by
`ts-literal-union` and `ts-string-union` when every member of the referenced
alias is valid for that kind. A declaration inside a function or namespace does
not resolve module-level constants or aliases. The
comparisons and `minSize` of that set are then skipped, so half of an inventory
never looks like a mismatch. To fix it, write the values out in the
declaration, or point `target` at the declaration that lists them. A spread
before `property` in the same entry is fine, because `property` overrides it.

For `ts-string-union` and `ts-literal-union`, use `Extract<A, B>` to keep
members of `A` in `B` or `Exclude<A, B>` to remove them. You can nest these
utilities. Both arguments must resolve under the selected kind's literal
rules. An operand may also reference `type A = (typeof channels)[number]`
when the same module declares `const channels = ["api", "mcp", "web"] as const`.
For example, `Exclude<A, "web">` yields `api` and `mcp`. A broad `string`,
an imported operand or a locally declared utility with the same name makes
the set unanalyzable. This includes a default-exported class or interface
named `Extract` or `Exclude`. A tuple operand such as `(typeof channels)[number]`
also works with `const channels = ['api', 'web'] as const satisfies readonly string[]`.
Keep the const assertion and omit explicit annotations and other casts that
could widen the tuple.

For `const X = { a: ['oak', 'ash'] }`, neither property extractor flattens
the array. Both report `target: X` with `property: a` as unanalyzable. Use `ts-array-literal` with
`target: X` and `property: a` (or `target: X.a`) for one literal array on a
module-level const object. The array can be frozen, as in
`const X = { a: Object.freeze(['oak', 'ash']) }`.
List only string literals or templates without
`${}` in nested arrays. Even a same-file const reference or a non-string
literal makes the array unanalyzable. Avoid spreads and computed keys.
Use static outer keys for `ts-const-object-property`. If a
key repeats, only its last entry supplies the selected property.

A declaration that does not exist is an empty set, so set `minSize: 1` to fail
when it is renamed. A missing module-level declaration is unanalyzable for
`ts-literal-union`, `ts-const-object-values` and `ts-array-literal` with a
`property` or dotted `target`.

`sql-enum` reads `CREATE TYPE <target> AS ENUM (...)`. The name may be quoted
and may have a schema on either side: `status`, `"Status"` and
`billing.status` are valid targets. Letter case is ignored unless two enums
differ only in case. When multiple schema-qualified enums share the target's name and no unqualified
declaration has that name, the set is unanalyzable until `target` names a
schema, such as `billing.status`. If an unqualified declaration of that name is
also present, an unqualified `target` selects it.
A declaration that is only quoted in a string or a comment is not read.
Use a single complete label list, such as `CREATE TYPE sky AS ENUM ('mist', 'fog')`.
The rule also reads dollar-quoted labels in `DO` blocks. Unreadable labels
and conflicting declarations skip comparisons and `minSize` under the
configured `unanalyzable` policy.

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

Set `minSize` on any set when an empty extract must fail closed. `equal-set`
treats two empty sets as equal, so a renamed pattern or missing directory
would otherwise pass. When an extract has fewer members than `minSize`, the
rule reports that set and skips comparisons that use it. Suppressing the
`minSize` finding allows those comparisons to run against the extracted values.
`minSize` defaults to `0` and is kind-agnostic. Use `minSize: 1` for live inventories such as
skill-directory captures.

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
limit; malformed `.json` fails with a JSON parse error), so no separate JSON
selector kind is needed.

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

## Fix

Add the missing value to the other set, remove stale values, replace a
dynamic call argument with a static string when it is part of the checked
finite set, restore the files or pattern that should populate a `minSize`
set, restore the YAML selector path and its `minSize: 1`, or narrow the
configured extraction.

## Suppression

Use `no-mistakes` suppression directives. A finding points at the
line of the compared YAML/JSON key (for example `updates.0.cooldown.exclude`)
or TypeScript declaration in the file that is missing the value. When the key
cannot be located, it falls back to the nearest ancestor key, then line 1.
