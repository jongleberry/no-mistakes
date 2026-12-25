---
section: breaking
---

### `resolve-check` accepts packages behind a catch-all alias, and types from `.d.ts` files

`resolve-check` and the `resolveCheckDependencies` report no longer call these imports
`unresolved`, so a run that exited 1 for them can now exit 0:

- A Node.js builtin, an installed package or a declared dependency, when a `paths` entry
  such as `"*": ["./src/shims/*"]` matches the name and has no file for it. These are
  `external`. A workspace package behind such an alias is `resolved`.
- A `.d.ts` file imported without `type`, when the TypeScript file uses the names only as
  types, or when the importing file is a `.d.ts` file. These are `resolved`.

A relative path, a name that nothing provides, and a path that an installed package
does not have stay `unresolved`. So does a `.d.ts` file whose names are used as values.

A missing file behind an alias is no longer reported when something else has the name:

- A workspace package or an installed package. The import loads that package.
- A dependency in a `package.json` above the importer that is not installed. Install the
  dependencies before the check to have the file reported.
- An installed package that cannot be judged: `exports` hides a file that exists or has a
  target that cannot be read, such as an array, there is a `typesVersions`, or
  `package.json` cannot be read.
- A Node.js builtin. This includes ordinary file names such as `events`, `constants`,
  `url` and `util`: with `"*": ["./src/*"]`, a deleted `src/events.ts` is not reported,
  because the import loads the builtin. It also includes any `node:` or `bun:` name.

With `verbatimModuleSyntax` or `emitDecoratorMetadata`, an import used only as a type can
still run. Its `.d.ts` file is `resolved` all the same.

The [saved example](../../test-cases/codebase-analysis/resolve-check-alias-fallthrough) shows
each case.
