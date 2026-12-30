# `forbidden-dependencies`

Prevents configured source roots from importing forbidden files or modules.

## Component scripts and MDX

A dependency path can cross a Vue, Svelte or Astro script or an MDX import.
Only a reached file whose script could supply a selected relationship can
make that part of the check inconclusive. A package-only check does not need
the script.

The rule follows local script sources through `import` edges. Missing and
broken external scripts go through `unanalyzable` only when the traversal
allows that edge. An asset-only or type-only check still reports an unreadable
inline script that could supply a selected relationship.
A root-relative URL counts only when it names a visible JavaScript
or TypeScript source in the project.

Browser scripts add no dependencies or diagnostics. These include URLs with
a scheme or leading `//`, scripts in `svelte:head`, and Astro scripts with
a computed `src` or any attribute besides `src`.

## Why and when

Use this rule when a code boundary must remain one-way, such as client code
that must not reach server-only modules through an indirect graph path.

## What it catches

It traces the configured relationship families from each selected root and
reports a path that reaches a forbidden file or module:

- Static `import` declarations, `export ... from` / `export * from` re-exports,
  CommonJS `require()` / `require.resolve()`, and literal dynamic `import()`.
- Compile-time type-only imports, inline `type` specifiers, type-only re-exports,
  `import("...").Type` references, and workspace type imports by default
  (`includeTypeImports: true`); set `includeTypeImports: false` to ignore
  type-only imports across graph edges, `node:*` built-in imports, and unresolved
  relative paths.
- Exact bare-importable Node.js built-in modules and subpaths in both spellings
  (`child_process` and `node:child_process`, `fs/promises` and `node:fs/promises`)
  on JS/TS import edges, without treating npm packages or subpaths
  (`process/browser`, `punycode/`), `node:`-only built-ins (`test` vs `node:test`,
  `test/reporters` vs `node:test/reporters`), or `package.json` dependencies as
  built-in aliases.
- Unresolved relative paths (such as `export * from "../missing/listener"`),
  matched against `forbiddenFiles` (and `exceptions[].allowedFiles`) using the
  normalized repository-relative path the import would have.
- NuGet `PackageReference` module nodes reached via `dotnet-project` match
  `forbiddenModules` case-insensitively to follow NuGet package identity; other
  module ecosystems and `forbiddenFiles` remain case-sensitive.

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

## Pages a Playwright spec opens

A boundary that is not limited to imports also follows a Playwright spec to the
pages it opens, because a spec depends on a page it never imports. This includes
a page that a page object, fixture or helper opens for the spec. In the
[saved fixture](../../fixtures/test-plan/playwright-page-objects), the spec calls
`new SettingsPage(page).open()`, and the boundary around `app/settings` reports the
spec. An import-only boundary stays quiet.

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
`import` plus `workspace` for import/module boundaries: by default
(`includeTypeImports: true`), `import` covers static, type-only, dynamic, and
`require()` imports and `workspace` follows runtime and type-only imports
through local workspace package entry points; set `includeTypeImports: false` to
ignore compile-time type-only imports and workspace type imports. Omitting
`relationships` uses every standard relationship family, including
routes, tests, queues, resources, and Playwright edges; keep that broader
behavior only when the boundary intentionally spans those domains.

A boundary that may or may not be crossed is not reported as clean. When the
graph cannot say whether a Rust name in one crate is the one another declares,
and a forbidden file lies behind that link, the rule reports that it cannot
verify the root, as an unanalyzable input and never as a proven dependency. See
[Names that repeat](../graph-edges.md#names-that-repeat).

Unused `exceptions[].allowedFiles` entries produce non-failing `unused-allow-entry` advisories by default only when all matching source roots and target files were checked with no graph parse failures and no unresolved resource read: a dynamic path, pattern or `cwd`, or a glob that cannot be parsed. Such a read inside a module-level callback, such as a test body, counts only for a rule that reaches that file. A rule that follows `md` links and reaches a Markdown page that cannot be read reports no unused entry either, because the page could link to any file. Overlapping exceptions are all credited when they suppress a forbidden dependency. Remove stale entries; narrowed scopes stay silent.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

With `reportUnusedAllowEntries: report` or `advise`, literal `exceptions[].allowedFiles` paths also
produce `unused-allow-entry` when the literal path is absent from both the
request inventory and disk, within the application's configured scope. Remove
the entry or fix its path. Existing excluded or ignored files and empty glob
matches stay silent; narrowed runs do not audit paths outside their scope.
See [allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/forbidden-dependencies.md).
