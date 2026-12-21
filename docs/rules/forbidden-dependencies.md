# `forbidden-dependencies`

Prevents configured source roots from importing forbidden files or modules.

## Why and when

Use this rule when a code boundary must remain one-way, such as client code
that must not reach server-only modules through an indirect graph path.

## What it catches

It traces the configured relationship families from each selected root and
reports a path that reaches a forbidden file or module. NuGet `PackageReference`
module nodes reached via `dotnet-project` match `forbiddenModules`
case-insensitively to follow NuGet package identity; other module ecosystems
and `forbiddenFiles` remain case-sensitive.

## Resource reads during class definition

When the boundary includes `resource`, a computed field key or field decorator
expression can reach a forbidden file as soon as the module defines the class.
In the [saved fixture](../../test-cases/rules/forbidden-dependencies/definition-time/fields.ts),
the boundary forbids both files.

```ts
import { readFileSync } from 'node:fs'

class Panel {
  [readFileSync('key.json', 'utf8')] = readFileSync('value.json', 'utf8')
}
```

The rule reports `key.json` because the class needs the field name immediately.
It leaves `value.json` unreported because the module never constructs or exports
`Panel`. An import-only boundary follows neither file read.

## Valid example

The public-boundary import in the compliant example passes because its selected
relationships cannot reach the server-only implementation.

```ts
// web/app/page.ts
export const page = true;
```

## Counterexample

```ts
// web/app/page.ts
import 'fs';
```

## Related rules

[`forbidden-workspace-closure`](forbidden-workspace-closure.md) checks package
manifest closure rather than source graph edges; [`server-route-client-boundary`](server-route-client-boundary.md)
is a narrower server-route policy.

Counterexample: client code importing a server-only package.

Compliant example: client code imports from `web/app/public-api.ts`, and that
public boundary owns any server-only implementation detail.

`relationships` limits which graph edges participate in reachability. Use
`import` plus `workspace` for import/module boundaries: `import` includes
static, dynamic, and `require()` imports as well as compile-time type-only
dependencies, while `workspace` follows imports through local workspace package
entry points. Omitting `relationships` uses every standard relationship family,
including routes, tests, queues, resources, and Playwright edges; keep that
broader behavior only when the boundary intentionally spans those domains.

Unused `exceptions[].allowedFiles` entries produce non-failing `unused-allow-entry` advisories by default only when all matching source roots and target files were checked with no graph parse failures. Overlapping exceptions are all credited when they suppress a forbidden dependency. Remove stale entries; narrowed scopes stay silent.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

With `reportUnusedAllowEntries: report` or `advise`, literal `exceptions[].allowedFiles` paths also
produce `unused-allow-entry` when the literal path is absent from both the
request inventory and disk, within the application's configured scope. Remove
the entry or fix its path. Existing excluded or ignored files and empty glob
matches stay silent; narrowed runs do not audit paths outside their scope.
See [allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/forbidden-dependencies.md).
