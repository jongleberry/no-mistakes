# `no-mistakes importers`

Literal dynamic imports, bare `require` calls, side-effect imports and TypeScript
`import("./prism").Gleam` expressions count once per importing file. These
loads establish a file dependency without implying a named runtime binding.
A computed path that could name the target leaves `partial` true and identifies
the caller in `incompleteFiles`.

A value import counts as a direct importer of both the TypeScript target and
the runtime entry when they differ. For example, a consumer of a package with
`index.d.ts` and `index.js` appears on both files. A type-only consumer appears
only on the declaration.

Direct importers identify the first consumers of a file. The dependents count
summarizes those consumers. An exact or wildcard package `imports` alias can
redirect to a workspace package's `exports`. The importer belongs to the file
selected by the import or require condition, even when the alias hides the
package name. Literal created-`require` aliases follow Node's runtime require
conditions and ordered array alternatives in the loader's package scope. That
loader does not use TypeScript `paths` aliases, an `import`-only export, or a
bundler-oriented `module` entry. A package without `exports` uses Node's legacy
CommonJS lookup: an exact `main`, its `.js`, `.json`, or `.node` variant, or a
matching legacy index file, never a TypeScript extension probe. A package-import
redirect that names a subpath must name the exact file; Node does not probe
extensions for that aliased subpath. A proven module or URL base narrows that
scope; an unproven base stays conservative. External redirects add no workspace
importer.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/importers.md)

A nested project's `baseUrl` and effective `paths` apply together. An alias
can point outside the base directory even when no file under it matches the
specifier. Relative targets inherited through `extends` use the nested
`baseUrl`. A root alias that does not apply to the caller adds no edge.
An explicit `--tsconfig` selects one configuration for all callers.
