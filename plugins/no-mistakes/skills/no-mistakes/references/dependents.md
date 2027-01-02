# `no-mistakes dependents` — full reference

Find every file that transitively imports the given file or named export.
Use `dependents` for new calls and `analyzeProject` reports. The deprecated
`related` alias remains compatible; executing that CLI alias emits a stderr
warning without changing its report.

## When to use a different tool

- Need a file's exported/imported **symbol list** (its public API) → `no-mistakes symbols`, not `no-mistakes dependents`.
- Need **line numbers** where a symbol is used → use `rg` on the files `no-mistakes dependents` returns.
- Need cross-package consumers by **package name** → run `no-mistakes dependents` on each entrypoint file.

## Usage

```
no-mistakes dependents <FILE[#SYMBOL]>... [--root <PATH>] [--tsconfig <FILE>] [--depth <N>]
           [--filter <GLOB>]... [--test <FRAMEWORK>]...
           [--target-module <GLOB>]...
           [--relationship <KIND>]... [--symbols]
           [--format <FORMAT>] [--json] [--timings] [-j <N>]
```

## How to invoke

```bash
# Find everything that imports a utility file (JSON — pipe or non-TTY)
no-mistakes dependents src/utils.mts --root /path/to/project

# Find only direct importers
no-mistakes dependents src/utils.mts --root /path/to/project --depth 1

# Symbol-level: find only files that import a specific export
no-mistakes dependents src/queues.mts#sendEmail --root /path/to/project

# Find only test files that depend on this file
no-mistakes dependents src/utils.mts --root /path/to/project --test vitest

# Follow only import edges (skip test/route/queue/md/ci/workspace edges)
no-mistakes dependents src/utils.mts --root /path/to/project --relationship import

# Editing an Angular fileReplacements file reaches the importers of the file it replaces
# (`via: angular-file-replacement`, one build at a time, including FILE#SYMBOL and JSON imports).
# Use --relationship angular-file-replacement to see only those edges.
# Unreadable angular.json or Angular project.json manifests emit an `angular-config-unreadable` diagnostic.
no-mistakes dependents src/environments/environment.production.ts --root /path/to/project

# Find conservative Playwright route-module importers
no-mistakes dependents web/components/dialog.tsx --root /path/to/project --relationship route-import

# Follow only test edges. Omit --relationship test to include ordinary imports.
no-mistakes dependents src/utils.mts --root /path/to/project --test vitest --relationship test

# Force one tsconfig (omit it to use the nearest covering visible config or ancestor fallback)
no-mistakes dependents src/utils.mts --root /path/to/project --tsconfig backend/tsconfig.json
```

## Flags

| Flag                     | Default                      | Description                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| ------------------------ | ---------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--root <PATH>`          | cwd                          | Project root                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `--tsconfig <FILE>`      | covering or ancestor config | Force one tsconfig. Omit it to use the nearest visible config whose files/include/exclude cover each file, or the nearest valid ancestor config when none covers it                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `--depth <N>`            | unlimited                    | Max traversal depth                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `--filter <GLOB>`        | none                         | Include only matching files (repeatable, OR)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `--target-module <GLOB>` | none                         | Include only matching external module nodes (repeatable, OR)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `--test <FRAMEWORK>`     | none                         | Expand to test globs for a framework such as `vitest`, `jest`, or `python` (repeatable)                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `--relationship <KIND>`  | all                          | Follow only edges of this kind (repeatable, OR). Values: `call`, `assertion-owner`, `import`, `import-static`, `import-dynamic`, `import-type`, `import-require`, `route-import`, `workspace`, `emitted-output`, `package`, `test`, `route`, `queue`, `md`, `ci`, `workflow`, `workflow-job`, `workflow-step`, `workflow-needs`, `workflow-uses`, `workflow-run`, `workflow-artifact`, `http`, `process`, `asset`, `react`, `dotnet`, `swift`, `terraform`, `python`, `go`, `rust`, `ruby`, `php`, `java`, `kotlin`, `elixir`, `dart`, `resource`, `generated-source`, `angular-file-replacement`, `trpc`, `all` |
| `--symbols`              | false                        | Walk symbol nodes in the dependency graph. Without it, `FILE#SYMBOL` still narrows through the export symbol index.                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `--format <FORMAT>`      | human (TTY) / json (pipe)    | Output format: `json`, `md`, `yml`, `paths`, `human`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `--json`                 | false                        | Shorthand for `--format json`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `--timings`              | false                        | Emit phase timings on stderr                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `-j / --jobs <N>`        | all cores                    | Worker threads. `0` or omitted = all cores. Honors `RAYON_NUM_THREADS`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |

`--test` uses discovered test paths when available. The built-in fallback
globs cover `vitest`, `jest`, `playwright`, `cargo`, `dotnet`, `swift`, `python`,
`go`, `rails`, `php`, `java`, `kotlin`, `elixir` and `dart`.

`--candidate-include` / `--candidate-exclude` and `--projection paths` are invalid on `dependents` and `related`; they are import-only inputs or `dependencies`-only projections.

Discovery is git-aware: tracked files plus untracked non-ignored files are considered, and `.gitignore`d files are skipped. Relationship filters also gate graph construction so unrelated edge producers are not run. Invalid relationship values fail at argument parsing.

## Symbol-level queries (`FILE#SYMBOL`)

Append `#SYMBOL` to a file path to find only files that may use that export. Use `#default` for the default export:

```bash
no-mistakes dependents src/queues.mts#sendEmail --root /path/to/project
```

- Follows named, renamed and `export *` re-exports through any number of barrels. Direct re-exports keep callers at depth 1. Importing a binding and then exporting the local name can add hops. `export *` does not carry `default`, or a name the barrel exports itself
- A file that takes only another name from the same barrel is left out, unless it depends on the symbol some other way
- `import()`, `require()` and `import("x")` types count for the names the file reads from them, by member access, destructuring or `.then()`. `import * as ns` narrows only to members read as `ns.name`. A module that is passed on whole (including `const { a } = ns`), or read in a way that is not recognized, counts as using every symbol
- React `lazy` and `next/dynamic` read `default` from `() => import("x")`. Any other function that receives the import counts as using every symbol
- `export * as ns` counts as using every symbol, and so does each file that imports `ns`
- `import "x"`, `void import("x")` and other loads whose module is unused count as using none, and so does a name destructured from `await import()` that the file never uses. A file with `import "./barrel"` still depends on the barrel, so it is listed after the files that use the symbol, at depth 2 or more
- `--relationship` narrows the files that load a whole module, such as `import-dynamic` for `import()`. Barrels, both `export *` and named re-exports, and files that import the symbol by name in a static `import` are listed with every `--relationship`, including `test` and `route`
- `#SYMBOL` syntax is for `no-mistakes dependents` named-export impact, and for `no-mistakes dependencies --relationship call` callable roots

## Check language scope first

An empty result with `unconfigured-language` proves nothing about usage.
Check `diagnostics` in dependency queries and `warnings` in `tests plan` and
`impacted-checks`. Add the directory to the setting named there, such as
`tests.python.packages`, `tests.go.modules`, `tests.rails.apps` or
`tests.php.apps`, then repeat the query.

An explicit `tests plan cargo` can discover a root Cargo manifest. For
`impacted-checks`, configure Rust packages or a Cargo test plan.

## Output

JSON excerpt (`--format json` or `--json` or non-TTY):

```json
{
  "roots": ["src/utils.mts"],
  "files": [
    { "path": "src/main.mts", "depth": 1, "via": ["import"] },
    { "path": "src/main.test.mts", "depth": 1, "via": ["test"] }
  ]
}
```

Paths (`--format paths`, for shell `$()`):

```
src/main.mts
src/other.mts
```

- `path` is relative to `--root`
- `via` lists edge kinds that reached each file (omitted when empty)

## Notes

- Static imports/re-exports, type-only imports/references, string-literal dynamic `import()`, and string-literal `require()` are tracked under `--relationship import`
- `--relationship route-import` follows runtime static imports/re-exports and
  literal dynamic imports without function-reachability pruning. It excludes
  type-only imports and `require()`. Use `route` for URL-route, Playwright
  route-test, and Next.js layout edges.
- `route-import` is excluded from unfiltered traversal and `all`; request it by
  name because its deliberately conservative closure is an alternate view.
- Route/queue edges are only active when `.no-mistakes.yml` defines the relevant config
- `http` edges connect static HTTP client paths, including non-interpolated template literals and configured Python, Go, Rust, Rails, PHP, Java, Kotlin, Elixir, and .NET client literals, to the file that stores the matching route. Python clients also link f-strings with whole-segment interpolations and candidate routes for local paths built with `.format()`, `%` or `+`
- `process` edges connect process launches (`spawn`, `exec`, `fork` and their `Sync` forms, `Bun.spawn`, `Bun.$`, Playwright `webServer`) to their entry files; [supported forms](limits-and-fallbacks.md#process-launch-forms)
- Patterns ending in `/` in `--filter` collapse results to that folder level

## Unreadable launch folders

`diagnostics` holds `unreadable-launch-folder` for a process launch that names a
file under a folder that is a variable, a computed value or an absolute path, as
in `spawn("pnpm", ["-C", dir, "exec", "node", "server.mjs"])`. `file` is the
launching file and `detail` gives the line and the names. It is also printed on
stderr. It appears when a root or a file in the result could be the named file. Write the folder as a literal relative path to get the link.

## PHP class references

Use `dependents src/Feeds/OrderMap.php --relationship php --format json` to
inspect `php-ref` alongside `php-use`. A class can refer to a neighbor in
its namespace without a file-level import. Fully qualified names and names
under a namespace alias also resolve to the declaring file.
An import gives `php-use`. Using the imported short name or its alias adds
no `php-ref`. The same file can show both edges to one declaration when it
also uses a fully qualified name. For example, the Laravel routes import
`App\Http\Controllers\UserController` and separately refer to
`\App\Http\Controllers\UserController::class`.

## Unplaced Rust names

`diagnostics` holds `unplaced-rust-name` when another crate may use a name of a
root or of a file in the result, but what it writes does not lead there: a
method on a value of an unwritten type, or a path that leads to no file.
`file` is the possible user and `candidates` the declaring file. No edge is
drawn: check the file before treating it as unaffected. `tests impact` follows
it, and `dead-exports` and `call-sites` count it.

For `dependents src/record.rs#len`, check each `.len()` receiver in the
reported files. This warning includes private and trait methods and skips
packages known to have no route to the target. Unknown package scope keeps
the warning. Query an associated function at the file containing its
`impl`, even if the implementation names a type alias.
