---
section: breaking
---

### `resolve-check` can exit 1 for a missing worker script

`resolve-check` now checks each literal `new URL("./file", import.meta.url)`.
When `new URL()` itself is the first argument of a `Worker` or `SharedWorker`
constructor call, its path starts with `./` or `../`, has a TypeScript or
JavaScript extension, and the script does not exist, the URL is `unresolved` and
the command exits 1 where it exited 0. `resolveCheck()` and the
`resolveCheckDependencies` report return `allResolve: false`. Correct the path
or restore the script.

Only a path that starts with `./` or `../` can fail. Any other path, such as
`@/workers/resize.worker.ts` or `package/worker.js`, names a file beside the
module first, and then a tsconfig alias, a `baseUrl` path or a workspace package.
When none of them has the file, the URL is `unknown`: a file of an installed
package is not part of the project, and an alias of the bundler config is not
read. The dependency graph follows the same paths, so `dependents` and test plans
can list more files.

Any other missing URL target is `unknown` and does not fail. That includes a
worker URL that is stored first, as in
`const url = new URL("./gone.worker.ts", import.meta.url); new Worker(url)`, and
a wrapper such as `new Worker(new URL("./gone.worker.ts", import.meta.url).href)`:
in both forms `new URL()` is not itself the first constructor argument. A worker
path without an extension, or with an extension that is not TypeScript or
JavaScript, is `unknown` too. A URL passed to a recognized file read or glob has
no row, so a missing file there is not reported.

### Nested tsconfig files now decide imports in graph queries

`dependencies`, `dependents`, `related` and `tests plan` now resolve each file
with the nearest `tsconfig.json` or `jsconfig.json` that covers it, also when
nothing refers to that config. A file that no config covers uses the nearest
valid ancestor config. Before, a nested config counted only in a workspace
package, in the folder of a configured test runner, or through `references`.
Without a change in your configuration:

- **Links can appear or disappear.** An alias of a nested config is now a link
  to a file. A link that resolved through the root config is gone when a nearer
  config has no such alias, or points it to another file. `tests plan` can then
  select other tests.
- **New diagnostics can appear.** A report can name a nested config that cannot
  be read or extended, or a folder whose configs leave a file undecided
  (`diagnostics`, or `warnings` in `tests plan`). A batched report of
  `analyzeProject()` names the same problems as its separate call. These
  diagnostics do not change the exit code.
- **Plans for native runners lose some warnings.** A plan for a framework that
  does not run JavaScript, such as `go` or `swift`, names a tsconfig problem only
  when its tests reach a TypeScript or JavaScript file, or when project `routes`
  cover one. A `cargo` plan names none.

`tsconfig_provenance` in the full JSON report shows the config that each
requested file uses; `--projection paths` leaves it out. To get a lost link back,
declare the alias in the nested config, or extend the config that has it. To
force one resolver for the whole request, pass `--tsconfig <file>` (`tsconfig` in
the Node API). See
[monorepo resolution](../../plugins/no-mistakes/skills/no-mistakes/references/monorepo-resolution.md).
