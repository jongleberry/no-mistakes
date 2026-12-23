# Monorepo resolution

The `no-mistakes dependencies`, `no-mistakes dependents`, and `no-mistakes symbols` binaries resolve imports using two mechanisms:

## 1. tsconfig path aliases

When a `tsconfig.json` is present, the binaries load `compilerOptions.paths` and apply them in longest-match-first order.

```json
{
  "compilerOptions": {
    "paths": {
      "@services/*": ["./backend/services/*"],
      "@shared/*": ["./shared/*"]
    }
  }
}
```

**Automatic workspace resolution:** for `dependencies`, `dependents`/`related`,
and `tests plan` with `--tsconfig` omitted, every valid git-visible `tsconfig.json`
joins the catalog. A `jsconfig.json` joins when no visible `tsconfig.json`
shares its directory, and project references add their referenced configs.
These commands select the nearest valid visible config whose `files`, `include`,
and `exclude` cover each importing source file, walking upward through ancestor
configs; project-referenced configs can also own files their project covers. If
none covers it, the nearest valid ancestor config is used. An import crossing a project
boundary continues with the target file's own config. Conflicting aliases
therefore do not leak between packages. Other symbol/query and rule projections
keep the rooted automatic catalog described in their own references.


```bash
no-mistakes dependents backend/services/auth.mts --root /project
```

**Explicit override:** `--tsconfig <FILE>` forces that one config for every
source in the request. Use it to debug an alias or preserve a legacy
single-config workflow. An explicit config can remain outside the analysis root.

**`tsconfig.extends` is followed:** if a workspace tsconfig extends a base config
that defines `paths`, inherited aliases resolve correctly.

## 2. npm workspace packages

The binaries load the root `package.json#workspaces` field (array or `{ packages }` object) and build a workspace map:

```json
{
  "workspaces": ["packages/*", "apps/*"]
}
```

Each workspace directory's `package.json` is read for `name`, `exports`, `module`, `main`, and `types`. When an import matches a workspace package name, it resolves to that package's entry point.

**Resolution chain:** static imports and dynamic `import()` match the `import` and `default` export conditions; type-only imports and re-exports use import mode with `types` also applicable; literal `require()` and `require.resolve()` match `require` and `default`. Applicable conditions are evaluated in package-manifest declaration order, matching Node and TypeScript. When neither the operation's applicable condition nor `default` resolves, no-mistakes retains the compatibility fallback to the other runtime condition and then `types`. Package entry fallback then uses `module` → `main` → `types` → `src/index.mts` → `index.mts`.

**Subpath exports:** exact subpaths and single-`*` export patterns use the same import/type/require condition selection. A fixed target selected for a wildcard key resolves every matching subpath to that file; a target with one `*` receives the captured subpath text. Targets with multiple `*` are ignored.

## Extension fallback

When a relative import has no extension, the resolver tries:
`.mts` → `.ts` → `.tsx` → `.mjs` → `.js` → `.jsx`

For directory imports (no file suffix), it appends `/index.<ext>` in the same order.

## Resolution priority

1. Relative path with extension fallback
2. tsconfig `paths` alias (longest match first)
3. npm workspace package by `name`
4. Non-workspace bare npm specifier → **terminal module node**. An edge _is_
   created, so the dependency shows up; the node is terminal because
   `node_modules` is never traversed. Node built-ins (`node:*`) and subpath
   imports (`#*`) produce no node at all.

## Common patterns

**Per-package tsconfig with aliases:**

```bash
# Force the package config to debug this package in single-config mode
no-mistakes dependents backend/services/auth.mts \
  --root /project \
  --tsconfig backend/tsconfig.json
```

**Multiple tsconfigs, one traversal:**
The automatic resolver uses each package's own config while one traversal crosses
packages. Use explicit `--tsconfig` only when you intentionally want the old
single-config behavior.

**Workspace entrypoints:**

```bash
# Who imports the @scope/core package (via workspace)?
no-mistakes dependents packages/core/src/index.mts --root /project --relationship workspace
```
