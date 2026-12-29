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
`symbols --mode signature-impact`, and `tests plan` with `--tsconfig` omitted, every valid git-visible `tsconfig.json`
joins the catalog. A `jsconfig.json` joins when no visible `tsconfig.json`
shares its directory, and project references add their referenced configs.
These commands select the nearest valid visible config whose `files`, `include`,
and `exclude` cover each importing source file, walking upward through ancestor
configs; project-referenced configs can also own files their project covers. If
none covers it, the nearest valid ancestor config is used. An import crossing a project
boundary continues with the target file's own config. Conflicting aliases
therefore do not leak between packages.

Without `--tsconfig`, `importers`, `exports-of`, `dead-exports` and
`call-sites` consider rooted configs, nested configs with an effective
`baseUrl`, and configs below those nested projects. Each importing file uses
its nearest covering config, so a child project can supply its own aliases
even when it has no `baseUrl` of its own.

### Rooted configs

A config is rooted when it sits in the root, a workspace package, or the folder of
a configured test runner config, or when `references` from such a config reach it.
Every other nested config is found only by the scan.

### Folders with several configs

When several configs in one folder cover a file, or none does, the steps below
choose. If they choose one of the configs that cover the file, its aliases
resolve and no report names it.

A solution-style folder holds a `tsconfig.json` that lists siblings such as
`tsconfig.app.json` and `tsconfig.node.json` in `references`. When none of them
covers a file, for example a test that `tsconfig.app.json` excludes, the choice
in that folder is:

1. The primary config (`tsconfig.json`, else `jsconfig.json`), when it declares
   `paths` or `baseUrl` itself or through `extends`.
2. Otherwise the referenced siblings, when they declare aliases and all resolve
   them the same way.
3. Otherwise no config in that folder. The search continues in the folder above.

Step 2 compares only `paths` and `baseUrl`. Siblings that share their aliases but
differ in `module`, `moduleResolution`, `customConditions`, or
`verbatimModuleSyntax` still count as equal, and the first one in path order
supplies those options. They can change which `exports` target of a package the
file resolves to. Make a config cover the file when that matters.

When the search ends without any config, the report names the first folder that
could not decide as `ambiguous-ownership` (`tsconfig-ambiguous-ownership` in
`tests plan`). It also does so when a config above is used but does not cover the
file, if the undecided folder is rooted, and when several configs cover the file
but another one is used. For a folder that is not rooted,
`dependencies` names only the files it read. To fix it, make one config cover the
file, or declare the aliases in the folder's `tsconfig.json`.

### Broken configs

- A config that cannot be parsed, or whose relative `extends` fails, owns no files.
- A config whose `extends` names a package that is not installed keeps its files
  and its own aliases. Only the options of that package are lost.
- A config with a missing reference, or one outside the root, keeps its files.

The problems of a rooted config are in every report, and a rooted config that
cannot be loaded blocks its folder. Any other broken config blocks nothing. The
report names it only when the query reads a file that the config decides or would
decide, or, when another config refers to it, a file in that config's folder. `dependencies` reads the files it reaches.
`dependents`, `related` and `tests plan` read every importer, because one that
lost its aliases is missing from the result. In `analyzeProject` each of these
reports names the same problems as its separate call.

`dependents`, `related` and a JavaScript `tests plan` leave out a file that no
config can change: it parses, and every module path in it is relative or
absolute. So a broken config that is not rooted is silent when only such files
are below it, and an undecided folder that is not rooted does not name them. In
`dependents` and `related` the queried file is the exception, because those
reports show its config. A `tests plan` shows no config, so it treats a changed
file like any other. Any other import keeps the problem in the report. That
includes a built-in such as `node:path` and an installed package, because `paths`
or `baseUrl` can send both to a local file, and a config that cannot be read does
not say whether it does.
These two cases also keep every such problem:

- `--relationship` selects no import edges, as in `--relationship test`.
- In `tests plan`, a helper loads a path that is not relative through the
  `require` that its caller passes in.

When a warning names a config, fix that config first. Until then, treat a missing
importer or test as possible.

A `tests plan` for a framework that does not run JavaScript, such as `go` or
`swift`, names a tsconfig problem only when its tests reach a TypeScript or
JavaScript file, for example a route they call, or when project `routes` cover
one. A `cargo` plan follows no import, so it names none.

```bash
no-mistakes dependents backend/services/auth.mts --root /project
```

**Explicit override:** `--tsconfig <FILE>` forces that one config for every
source in the request. Use it to debug an alias or preserve a legacy
single-config workflow. An explicit config can remain outside the analysis root.

**`tsconfig.extends` is followed:** if a workspace tsconfig extends a base config
that defines `paths`, inherited aliases resolve correctly. `${configDir}` in an
inherited value is the folder of the config that is loaded as a project, not the
base folder, so several packages can share one base.

**Packages in `extends` are followed when installed:** `"extends":
"@scope/tsconfig"` reads the config from `node_modules`, and its relative values
start at the folder the package really is in, also for a workspace link. Run the
install first: without the package its aliases are unknown and a warning names
it. A package's `exports` map is followed with the conditions of `require`; when
it gives no file, the package's files are searched.

## 2. npm workspace packages

The binaries load the root `package.json#workspaces` field (array or `{ packages }` object) and build a workspace map:

```json
{
  "workspaces": ["packages/*", "apps/*"]
}
```

Each workspace directory's `package.json` is read for `name`, `exports`, `module`, `main`, and `types`. When an import matches a workspace package name, it resolves to that package's entry point.

**Resolution chain.** Static value imports normally match `import` and `default`. When the owning project's `compilerOptions.module` is `Node16` or `NodeNext`, they follow the emitted module format. A `.cts` or `.cjs` file uses `require`, and a `.mts` or `.mjs` file uses `import`. For `.ts` and `.js`, the nearest package manifest selects `import` with `"type": "module"` and `require` otherwise.

Dynamic `import()` always uses import mode. Type-only imports and re-exports use import mode with `types` also applicable. Literal `require()` and `require.resolve()` match `require` and `default`. Applicable conditions are evaluated in package-manifest declaration order, matching Node and TypeScript. When neither the operation's applicable condition nor `default` resolves, no-mistakes retains the compatibility fallback to the other runtime condition and then `types`. Package entry fallback then uses `module` → `main` → `types` → `src/index.mts` → `index.mts`.

**Unbuilt packages:** when the selected root target does not exist, such as `./dist/index.d.ts` or `./dist/index.cjs` before a build, every import kind falls back to the package entry. A `require()` and a value import selected by a tsconfig `customConditions` entry stay unresolved when their target is missing but the JavaScript `import` target exists, because that package is broken rather than unbuilt. Subpath exports have no entry fallback.

**Subpath exports:** exact subpaths and single-`*` export patterns use the same import/type/require condition selection. A fixed target selected for a wildcard key resolves every matching subpath to that file; a target with one `*` receives the captured subpath text. Targets with multiple `*` are ignored.

## Extension fallback

When a local JavaScript implementation has an adjacent declaration, an explicit
type-only import or re-export uses the declaration (`.d.ts`, `.d.mts` or
`.d.cts`). A runtime load still uses the implementation. A TypeScript source
already selected by extension substitution keeps priority.

When a relative import has no extension, the resolver tries:
`.mts` → `.ts` → `.tsx` → `.mjs` → `.js` → `.jsx`

When a relative import or alias names an emitted file that does not exist (`.js`, `.jsx`, `.mjs`, `.cjs`), it resolves to the TypeScript source, as TypeScript does.

For directory imports (no file suffix), it appends `/index.<ext>` in the same order.

## Resolution priority

1. Relative path with extension fallback
2. tsconfig `paths` alias (longest match first)
3. npm workspace package by `name`
4. Non-workspace bare npm specifier → **terminal module node**. An edge _is_
   created, so the dependency shows up; the node is terminal because
   `node_modules` is never traversed. Node built-ins (`node:*`) produce no node.

Package `imports` can resolve a `#` specifier to a workspace file.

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

### Analyze sibling repositories

Save `.no-mistakes.yml` in the parent of all three checkouts.

```yaml
tests:
  go: { modules: [client, consumer] }
  python: { packages: [api] }
projects:
  shop:
    type: server
    root: api
    routes: ["**/urls.py"]
```

From the parent, run `no-mistakes server edges --root . --format json` or
`no-mistakes dependents api/shop/views.py --root . --format json`.
When an input falls outside `--root`, move the analysis root up and rewrite
the paths relative to it.
