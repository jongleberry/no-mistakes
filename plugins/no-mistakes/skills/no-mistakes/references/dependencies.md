# `no-mistakes dependencies` — full reference

Find every file that the given file(s) transitively import.

Check `diagnostics` for `unconfigured-language` before treating an empty
result as proof that a file has no dependencies. The language frontend
could not cover that input. Add the containing project to the setting
named in the warning and rerun the query. For example, if a Cargo
workspace excludes a crate, list that crate explicitly in
`tests.rust.packages` alongside the workspace root.

`tests plan` and `impacted-checks` report the same diagnostic in `warnings`,
including when `--generic-only` follows dependencies for command
`entrypoints`. With no configured Rust packages, active Cargo discovery
recognizes standalone crates by their own manifests and shared files that
members compile through `#[path]` or `include!`. A root `Cargo.toml` alone
does not cover a Rust file that no package owns.

For a persistent production-to-test boundary, configure
[`forbidden-dependencies`](rules/forbidden-dependencies.md#glob-semantics)
and run `no-mistakes check --root /path/to/project --format json`. Its glob
`roots` and `excludeRoots` select origins, `forbiddenFiles` matches transitive
targets, and `exceptions: [{ roots, allowedFiles }]` permits file targets only
for matching origins. An allowed intermediate helper does not hide a different
forbidden dependency further along the path.

## When to use a different tool

- Need a file's exported/imported **symbol list** (its public API) → `no-mistakes symbols`, not `no-mistakes dependencies`.
- Need files that **depend on** a file (reverse direction) → `no-mistakes dependents`, not `no-mistakes dependencies`.
- Need **line-level use sites** of a specific symbol → use `rg` on the result set.
- Need to look at a **workspace package** as a whole (entrypoints, cross-package consumers) → run `no-mistakes dependencies` on the package's entrypoint files (typically `index.mts`).

## Usage

```
no-mistakes dependencies <FILE>... [--root <PATH>] [--tsconfig <FILE>] [--depth <N>]
             [--filter <GLOB>]... [--candidate-include <GLOB>]... [--candidate-exclude <GLOB>]...
             [--projection graph|paths] [--test <FRAMEWORK>]...
             [--relationship <KIND>]... [--symbols]
             [--format <FORMAT>] [--json] [-j <N>]
```

## How to invoke

```bash
# Find all transitive imports of a file (JSON output — pipe or non-TTY)
no-mistakes dependencies src/main.mts --root /path/to/project

# Limit to direct imports only
no-mistakes dependencies src/main.mts --root /path/to/project --depth 1

# Only include test files in the result
no-mistakes dependencies src/main.mts --root /path/to/project --filter '**/*.test.mts'

# Use --test shorthand for well-known test globs
no-mistakes dependencies src/main.mts --root /path/to/project --test vitest

# Follow only import edges (skip test/route/queue/md/ci/workspace edges)
no-mistakes dependencies src/main.mts --root /path/to/project --relationship import

# Bound the initial inventory and emit compact `{ files, diagnostics }` JSON
no-mistakes dependencies web/app/page.tsx --root /path/to/project \
  --relationship import-static --relationship import-dynamic --relationship import-type \
  --candidate-include 'web/**' --candidate-exclude '**/*.test.*' \
  --projection paths --format json

# Follow the conservative runtime module closure used by Playwright routes
no-mistakes dependencies web/app/page.tsx --root /path/to/project --relationship route-import

# Collapse results to folder level
no-mistakes dependencies src/main.mts --root /path/to/project --filter 'backend/services/*/'

# Output as Markdown
no-mistakes dependencies src/main.mts --root /path/to/project --format md

# Force one tsconfig (omit it to use the nearest covering visible config or ancestor fallback)
no-mistakes dependencies src/main.mts --root /path/to/project --tsconfig tsconfig.base.json
```

## Flags

| Flag                         | Default                      | Description                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| ---------------------------- | ---------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--root <PATH>`              | cwd                          | Project root                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `--tsconfig <FILE>`          | covering or ancestor config | Force one tsconfig. Omit it to use the nearest visible config whose files/include/exclude cover each file, or the nearest valid ancestor config when none covers it                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `--depth <N>`                | unlimited                    | Max traversal depth                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `--filter <GLOB>`            | none                         | Include only matching files (repeatable, OR). Post-traversal.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `--candidate-include <GLOB>` | all visible                  | Initial import-only inventory (repeatable, OR). Not `--filter`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `--candidate-exclude <GLOB>` | none                         | Subtract from the initial inventory. Reachable imports still escape.                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `--projection <KIND>`        | `graph`                      | `graph` keeps the full JSON node list. `paths` with JSON is `{ files, diagnostics }`.                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `--target-module <GLOB>`     | none                         | Include only matching external module nodes (repeatable, OR)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `--test <FRAMEWORK>`         | none                         | Expand to test globs for a framework such as `vitest`, `jest`, or `python` (repeatable)                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `--relationship <KIND>`      | all                          | Follow only edges of this kind (repeatable, OR). Values: `call`, `assertion-owner`, `import`, `import-static`, `import-dynamic`, `import-type`, `import-require`, `route-import`, `workspace`, `emitted-output`, `package`, `test`, `route`, `queue`, `md`, `ci`, `workflow`, `workflow-job`, `workflow-step`, `workflow-needs`, `workflow-uses`, `workflow-run`, `workflow-artifact`, `http`, `process`, `asset`, `react`, `dotnet`, `swift`, `terraform`, `python`, `go`, `rust`, `ruby`, `php`, `java`, `kotlin`, `elixir`, `dart`, `resource`, `generated-source`, `angular-file-replacement`, `trpc`, `all` |
| `--symbols`                  | false                        | Include exported symbol nodes. Not valid together with `--candidate-include` or `--candidate-exclude`.                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `--format <FORMAT>`          | human (TTY) / json (pipe)    | Output format: `json`, `md`, `yml`, `paths`, `human`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `--json`                     | false                        | Shorthand for `--format json`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `-j / --jobs <N>`            | all cores                    | Worker threads. `0` or omitted = all cores. Honors `RAYON_NUM_THREADS`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |

`--test` uses discovered test paths when available. The built-in fallback
globs cover `vitest`, `jest`, `playwright`, `cargo`, `dotnet`, `swift`, `python`,
`go`, `rails`, `php`, `java`, `kotlin`, `elixir` and `dart`.

With `--symbols`, a namespace read as `ns.name` lists only that export, also in `<ns.Name></ns.Name>`, `extends ns.Name` and `typeof ns.name`. A file that only exports it again (`export { ns }`) lists none. One that is used whole, such as `const { a } = ns` or `f(ns)`, lists every export of the module, because the file may read any of them. The output does not mark such rows.

Discovery is git-aware: tracked files plus untracked non-ignored files are considered, and `.gitignore`d files are skipped. `--relationship import` follows reachable imports, including literal dynamic imports and `require()`. Invalid relationship values fail at argument parsing.

## Output

JSON excerpt (`--format json` or `--json` or non-TTY):

```json
{
  "roots": ["src/main.mts"],
  "files": [{ "path": "src/utils.mts", "depth": 1, "via": ["import"] }]
}
```

Paths (`--format paths`, for shell `$()`):

```
src/utils.mts
src/helpers.mts
```

Human (TTY default):

```
src/main.mts
  src/utils.mts
    src/helpers.mts
```

- `path` is relative to `--root`
- `depth` starts at 1
- `via` lists edge kinds that reached each file (omitted when empty)

## Notes

- Bare npm specifiers (`express`, `@scope/pkg`) are terminal module nodes
- `package.json` dependency declarations are reported as `package` edges
- Static imports/re-exports, type-only imports/references, string-literal dynamic `import()`, and string-literal `require()` are tracked under `--relationship import`
- `--relationship import-dynamic` follows every string-literal `import()`,
  including `if`/`switch`, nested functions, and JSX handlers
  (`conditional-dynamic-import` when the call graph does not prove execution)
- A `require()` that the call graph does not prove is `conditional-require`, for example
  in a test callback or a `module.exports` function
- `--relationship route-import` follows runtime static imports/re-exports and
  literal dynamic imports without function-reachability pruning. It excludes
  type-only imports and `require()`. Use `route` for URL-route, Playwright
  route-test, and Next.js layout edges.
- `route-import` is excluded from unfiltered traversal and `all`; request it by
  name because its deliberately conservative closure is an alternate view.
- Route/queue edges are only active when `.no-mistakes.yml` defines the relevant config
- Patterns ending in `/` in `--filter` collapse results to that folder level
- `#SYMBOL` syntax selects a callable for `--relationship call`; other relationships ignore it (use `dependents` for named-export impact)

## Unreadable launch folders

`diagnostics` holds `unreadable-launch-folder` for a process launch that names a
file under a folder that is a variable, a computed value or an absolute path, as
in `spawn("pnpm", ["-C", dir, "exec", "node", "server.mjs"])`. `file` is the
launching file and `detail` gives the line and the names. It is also printed on
stderr. It appears when the launching file is a root or in the result. Write the folder as a literal relative path to get the link.

## Unplaced Rust names

`diagnostics` holds `unplaced-rust-name` when a name in one crate may or may not
be one that a file in another crate declares: a method on a value whose type the
file does not write, such as `make().limit()`, or a path into a dependency that
leads to no file, as inside `println!`. `file` uses the name, `candidates`
holds the declaring file, and no edge is drawn. It is also printed on stderr.
Treat the two files as possibly related. Import the type (`use tally::Ledger;`)
to get the edge.

### Go routes

Run `server routes --format json` to locate a registration made through
`gin.IRouter` or `gin.IRoutes`. For an inline handler on any supported Go router,
inspect the reported file and line. There is no separate handler name to look up.

### Django URL patterns

Run `server routes --format json` and check stderr for unresolved patterns.
Use the line in the included URL configuration to inspect a mounted handler.
For HTTP dependencies, match the public path including every parent prefix.
Check the last assignment to `urlpatterns` and any local lists it references.
For a REST framework router, publish `router.urls` through `urlpatterns`
or `include(router.urls)`. Check the view set for supported methods.
Use `server edges --format json` to verify a client call against the detail pattern.
For a string include, follow the route edge from the parent URL module to
the included file. Check stderr and test plan warnings for
`django-route-unresolved`. Registrations inside `if`, `for` and `try` blocks
are omitted from routes and HTTP edges. Check those blocks, format suffixes,
language prefixes and imported pattern lists before relying on an empty result.

### Django management commands

A Python plan reports `django-settings-unresolved` when a package calls
`call_command` and the planner cannot read `INSTALLED_APPS`. In the named
settings file, define the apps as a literal list or tuple and keep additions
literal. A list inherited through a star import or built from environment
values can hide command owners. Changes to the settings, possible commands
or their dependencies can trigger suite fallback.

### PHP class imports

For `use DateTime;`, check for a global declaration of `DateTime`. To import a
project class in a namespace, write its full name, for example
`use App\Utils\DateTime;`. An alias changes the name used locally.

An alias applies to subsequent declarations. If several files in the app
declare the same full class name, the graph lists all possible targets.
Check the bootstrap to determine which one loads.
