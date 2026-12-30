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
reports a path that reaches a forbidden file or module.

## Options and defaults

`roots` selects literal files, directories, or glob patterns as boundary origins.
`excludeRoots` removes origins using the same selectors. `forbiddenModules` and
`forbiddenFiles` are glob patterns for blocked module specifiers and file paths.
`relationships` selects graph edge kinds. Omitted `relationships` follows all
standard edge families; other lists default empty. `includeTypeImports` defaults
to `true`, following compile-time type-only imports (`type-import`, including
`import type`, inline `type` specifiers, `export type ... from`, and
`import("...").Type`) and workspace type imports (`workspace-type-import`)
alongside `node:*` and unresolved-relative type-only imports; set
`includeTypeImports: false` to turn type-only imports off across all of them.

With `resource` enabled, check computed field keys and field decorator expressions
when a class has no callers. Their literal file reads run during class definition.
Use `relationships: [import]` only for a boundary intended to cover imports alone.

Directory roots select source files recursively from the request's discovered
graph, within the rule's project, include, and exclude filters. File roots remain
valid, missing roots are skipped, and overlapping roots select each source once.
Each finding names its source file; findings backed by canonical graph nodes
include a `Reproduce: no-mistakes dependencies ...` query for that file, while
supplemental `node:*` and unresolved-relative findings omit `Reproduce:` because
those targets have no graph nodes.
Reachability may follow dependencies outside the origin directory. Default
relationships retain that support across configured source boundaries. React
render analysis skips its detailed walks only when the existing component
extractor proves the complete file result is empty; exported components keep
full analysis. Explicit `relationships: [import]` requests no React facts.

```yaml
projects:
  web:
    root: web
rules:
  - rule: forbidden-dependencies
    projects: [web]
    options:
      roots: ["web/app"]
      forbiddenModules: ["fs", "child_process"]
      includeTypeImports: false
      relationships: [import, workspace]
```

### Glob semantics

File globs match paths relative to the invocation root, using `/` separators.
They support `*`, `**`, `?`, character classes such as `[ab]`, and brace
alternatives such as `{ts,tsx,mts}`. Matching is case-sensitive; `*` can span
path separators, as in the existing `forbiddenFiles` matcher. Prefer `**` when
expressing recursive directory policies explicitly. NuGet `PackageReference`
module nodes reached via `dotnet-project` match `forbiddenModules`
case-insensitively to follow NuGet package identity (reporting the original
`PackageReference` spelling in `target` and `Reproduce:` commands). On JS/TS
import edges (`import`, `type-import`, `dynamic-import`,
`conditional-dynamic-import`, `require`, `conditional-require`,
`require-resolve`), exact
bare-importable Node.js built-ins and built-in subpaths match in both directions
(`child_process` and `node:child_process`, `fs/promises` and `node:fs/promises`,
or `node:*` matching `child_process`), reporting the authored specifier spelling
(`no-mistakes dependencies --target-module` continues to match graph module
nodes without `node:` aliasing). Packages, npm subpaths (`process/browser`,
`punycode/`), and `node:`-only built-ins (`test` vs `node:test`, `test/reporters`
vs `node:test/reporters`, `sqlite` vs `node:sqlite`, and `package.json`
`package` edges) are never treated as built-in aliases. Other
module ecosystems and `forbiddenFiles` remain case-sensitive. Patterns do not
resolve import specifiers for existing files: the shared resolver resolves
imports first, and the rule matches their canonical graph file paths. When a
relative specifier (`./...`, `../...`, `.`, `..`) does not resolve on disk, the
rule normalizes it against the importing file's directory and matches
`forbiddenFiles` (and `exceptions[].allowedFiles`) against the repository-relative
path the import would have (for example, `export * from "../missing/listener"`
in `packages/web/src/index.ts` matches `packages/web/missing/listener`).

Root patterns expand only over the request's discovered graph files; they do
not walk the filesystem or widen the configured project/include scope. Literal
(non-glob) file and directory roots, including absolute paths, also intersect
the prepared file universe: an existing path outside that universe selects
nothing, and a directory selects only its files already in that universe.
A valid pattern with no matches selects nothing. Overlapping selectors
select each origin once. Use `excludeRoots` or the rule's top-level `exclude`
to remove test files as origins; excluding an origin does not remove that file
as a reachable forbidden target. Use explicit exclusions rather than `!` patterns.
Malformed glob patterns fail configuration loading. The diagnostic identifies
the invalid list item and its source location, and `check` exits with code 2.
An existing literal file or directory takes precedence over glob interpretation,
so a literal root containing brackets remains usable. For an absolute pattern
under the invocation root, glob syntax applies only to the path after that root.

### Per-root exceptions

`exceptions` is a list of `{ roots, allowedFiles }` objects, defaulting to `[]`.
The configuration loader rejects unknown keys within these objects.
Its `roots` uses the same origin selectors. Its `allowedFiles` uses the same
root-relative target globs as `forbiddenFiles`. Matching exceptions allow only
those file targets for that particular origin; their allowed target sets are
combined when several entries match. They do not allow forbidden modules and
do not change other origins. Traversal continues through allowed files, so an
allowed helper that reaches another forbidden file still produces a finding.

For example, keep production code from reaching tests or stories, while allowing
one coverage script to reach a particular helper directory:

```yaml
rules:
  - rule: forbidden-dependencies
    scope: repository
    options:
      roots:
        - "backend/{api,services,workers}/**"
        - "web/**"
        - "ci/check-*.mts"
      excludeRoots:
        - "**/*.{test,spec}.{ts,tsx,mts}"
        - "**/vitest.setup*.{ts,mts}"
        - "**/test-helpers/**"
        - "**/__tests__/**"
        - "**/__fixtures__/**"
        - "**/*.stories.*"
        - ".storybook/**"
      forbiddenFiles:
        - "**/*.{test,spec}.{ts,tsx,mts}"
        - "**/vitest.setup*.{ts,mts}"
        - "**/test-helpers/**"
        - "**/__tests__/**"
        - "**/__fixtures__/**"
        - "**/*.stories.*"
        - ".storybook/**"
      exceptions:
        - roots: ["ci/check-coverage-scope.mts"]
          allowedFiles: ["test-helpers/vitest-config/**"]
      relationships: [import, workspace]
```

A production file importing a shared utility that imports a test helper fails
transitively. A test importing production code does not fail this policy when
the test is excluded as an origin. The script exception permits only matching
helper targets; it cannot reach other test helpers or stories.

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

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

An undecided Rust name follows `options.unanalyzable` (`report` by default,
`advise` or `ignore`). The graph has no edge for a name that may or may not be
one another crate declares, such as `limit` in `make().limit()`. When a root
would reach a forbidden file only if that link is real, the rule says
`cannot verify whether <root> reaches forbidden '<file>'` and names the file and
the name. The rule's `message` does not replace that text. This applies when
`relationships` is empty or holds `rust` or `all`.
To settle it, import the type that declares the method, or write the full path.
While such a link leads to a forbidden file, unused `allowedFiles` entries are
not reported for that application.

The same option applies when a required component script is missing, uses
an unsupported language or has a syntax error. Unresolved JavaScript
specifiers remain explicit graph facts.

One gap is not reported: a process launch whose folder cannot be read, such as
`env -C $DIR node x.mjs`, has no `process` edge, and the check passes over it.
A forbidden file reached only through that launch gives no finding. To have it
checked, write the folder as a literal relative path. `no-mistakes dependencies`
on the file that launches reports these launches as `unreadable-launch-folder`.

## Related rules

[`forbidden-workspace-closure`](forbidden-workspace-closure.md) checks package
manifest closure rather than source graph edges; [`server-route-client-boundary`](server-route-client-boundary.md)
is a narrower server-route policy.

Counterexample: client code importing a server-only package.

Compliant example: client code imports from `web/app/public-api.ts`, and that
public boundary owns any server-only implementation detail.

## Fix

Move the dependency behind an allowed boundary or remove the import.

`relationships` limits which graph edges participate in reachability. Use
`import` plus `workspace` for import/module boundaries: by default
(`includeTypeImports: true`), `import` covers static, type-only, dynamic, and
`require()` imports, and `workspace` follows runtime and type-only imports
through local workspace package entry points; set `includeTypeImports: false`
when compile-time type-only imports are allowed across the boundary. Omitting
`relationships` uses every standard relationship family, including routes,
tests, queues, resources, and Playwright edges; keep that broader behavior only
when the boundary intentionally spans those domains.

## Suppression

Suppression caveat: suppress only with a `no-mistakes` directive and a concrete
justification, and prefer narrowing `forbiddenModules` or configured roots when
the boundary is intentionally allowed. Review suppressions during boundary
changes.
Findings attach to the selected origin at line 1. When an import statement in
the origin leads to the target, the message names its line. For example, place
`// no-mistakes-disable-file forbidden-dependencies -- temporary boundary migration`
in that origin file. A directive in the forbidden target does not suppress a
finding attached to a production origin.

Unused `exceptions[].allowedFiles` entries produce non-failing `unused-allow-entry` advisories by default only when all matching source roots and target files were checked with no graph parse failures and no unresolved resource read: a dynamic path, pattern or `cwd`, or a glob that cannot be parsed. Such a read inside a module-level callback, such as a test body, counts only for a rule that reaches that file. A rule that follows `md` links and reaches a Markdown page that cannot be read reports no unused entry either: fix the page (restore it, make it readable, or save it as UTF-8) to audit the entries again. Overlapping exceptions are all credited when they suppress a forbidden dependency. Remove stale entries; narrowed scopes stay silent.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

With `reportUnusedAllowEntries: report` or `advise`, literal `exceptions[].allowedFiles` paths also
produce `unused-allow-entry` when the literal path is absent from both the
request inventory and disk, within the application's configured scope. Remove
the entry or fix its path. Existing excluded or ignored files and empty glob
matches stay silent; narrowed runs do not audit paths outside their scope.
See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).
