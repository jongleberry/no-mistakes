<!-- cspell:ignore Npgsql -->

# Unreleased changes

## Breaking

### `resolve-check` passes an import of a git-ignored file

An import of a file that Git ignores, such as a generated module, was
`unresolved`. It now has the new status `ignored` and an `ignoredBy` object with
the file and the ignore rule. It does not fail the check, so the command can exit
0 where it exited 1, and `resolveCheck()` and the `resolveCheckDependencies`
report can return `allResolve: true`.

Who is affected, and what to do:

- A caller that reads `status`: handle `ignored`. The row has no `resolved`
  value and its specifier is not under `unresolved`.
- A caller that relied on the failure, for example to notice that generated files
  are missing: fail on rows whose `status` is `ignored`.

Two real mistakes can now pass, and their rows are `ignored`. A build output that
is left on disk after its source was removed or renamed passes on that machine;
a fresh checkout still fails. A value import of a module that only has a
declaration, such as `x.d.ts`, passes when an ignore rule covers the missing
`x.js`, because that looks the same as a checkout that has not built yet.

A type import of `./x.mts`, `./x.cts`, `./x.ts`, `./x.tsx` or `./x.jsx` now resolves to
`x.d.mts`, `x.d.cts` or `x.d.ts` when nothing else matches, as in TypeScript. The
graph gains these `type-import` edges, so `dependents` and `tests plan` can return
more files, and [`forbidden-dependencies`](rules/forbidden-dependencies.md) can
report a path through one.

### A path in `filesystem.skipDirectories` now applies to `complexity` and `unique-exports`

A repository-relative entry such as `web/gen` already left that folder out of
filesystem rules, but `complexity` and `unique-exports` reported findings there.
They now leave it out too, unless the rule names the folder.

A name written with a trailing slash, such as `gen/`, now means the same as
`gen` to those two rules, so both stop reporting findings in every folder named
`gen`. Filesystem rules still skip only a top-level `gen` for it.

- Those two rules stop reporting findings in a folder listed by path. A rule
  still reads it when a project root of the rule reaches into it, or when the
  rule has an `include`: the `include` alone then decides, so a broad one such as
  `**/*.ts` keeps the folder. With `baselineRatchet`, dropped entries are stale
  and the check exits 1 until you run it with `--write-baseline`.
- A `complexity` or `unique-exports` disable comment inside a folder that is now
  left out is unused, also in a nested `gen` folder for `gen/`. So is a
  `unique-exports` comment whose only duplicate is in such a folder. With
  `reportUnusedDisableDirectives: report`, `check` then exits 1: delete the
  comment.
- Checks that link files, such as `queues` and `forbidden-dependencies`, still
  read a folder listed by path.
- `unique-exports` can finish where it was incomplete. Its own `include` reads a
  skipped folder, built in or configured, that it writes out (`web/gen/**`) or
  names after a leading `**/`. A file that only another rule's `include` reopens
  is left out.
- In `test-no-unmocked-dynamic-imports`, a plain name such as `gen` now skips a
  folder of that name at any depth, not only at the repository root.
- That rule can report more. It now reads a skipped folder that its project root
  or `include` names, also one listed by path (`web/gen`), a top-level one listed
  by name and a built-in one such as `fixtures`. It did not follow a dependency
  into those before, so a `check` that passed can now exit 1: mock the reported
  import. In the
  [saved example](../test-cases/check-discovery/skip-named-dynamic/fixture/path.yml),
  the project root is `web/gen` and `skipDirectories` lists `web/gen`.

The [saved example](../test-cases/check-discovery/skip-path-entries) shows each
case.

### `react check` and `tests why` print empty results in JSON and YAML

`react check --format json` and `--format yml` now print an empty list when
there is nothing to report, and `tests why --format json` prints `{}`. A script
that read empty output or the `No path found` sentence as "nothing" must parse
the empty value.

### React, fetch and Playwright reports name a file they cannot read

`fetches`, `react analyze`, `react check` and the fetch rows of the Playwright
commands now read `.js`, `.mjs` and `.cjs` files that contain JSX. A file that
cannot be read or parsed no longer ends a report, apart from the cases below. It
was skipped without a word when a page or component imported it, and ended the
command when it was a target.

- `fetches`, `playwright check`, `edges`, `related` and `tests`, and their Node
  calls, name the file in the new `incompleteFiles`. The CLI also warns on stderr.
- `react analyze` and `react check` name it on stderr. `reactAnalyze()` and
  `reactCheck()` still return arrays; `includeDiagnostics: true` returns an
  object with `incompleteFiles`.
- **Exit 0 where it was 2:** `fetches` and `react analyze`, when a page or a
  target does not parse. Read `incompleteFiles` or stderr if your script relied on
  that failure.
- **Still exit 2:** the Playwright commands, for a file that does not parse under
  the selector roots, or anywhere behind a route when a test uses a text locator
  that matches app text (`getByText("Save")`). JSX in a `.js` file counts as that.
  `check` with a Playwright rule is then incomplete and exits 1.
- `react check` still exits 2 when a target does not parse, and now also prints
  the violations of the other files. `reactCheck()` still rejects.
- **Exit 2 where it was 0:** `react check --assert-no-fetch`, when a component
  has no violation and one that it renders, directly or through others, is in a
  file that does not parse. This also holds when another component of the same
  file has a violation. 0.117.0 passed without a message, and `reactCheck()`
  returned an empty array. The call now rejects, as it already did in
  `analyzeProject()`, unless `includeDiagnostics` is set. Fix the file that the
  message names. A broken file behind a child that is
  [not followed](rules/assert-no-fetch.md#what-it-catches), such as a component
  passed as a value, is not named, and the check can still pass.
- **Exit 2 where it was 0:** `react check --assert-no-fetch` without a target, or
  with a glob such as `src/**` that matches it, when a `.mjs` or `.cjs` file does
  not parse. These files are now read, as they are by `react analyze`. Use a
  narrower glob to leave them out.
- **More findings:** `react check --assert-no-fetch` and the `assert-no-fetch`
  rule can report components in `.js` files, and calls behind them.

### Node React calls use `tsconfig` and reject a missing or invalid file

`reactAnalyze()`, `reactCheck()` and `reactUsages()` ignored the `tsconfig`
option before. Each now resolves imports with it, which can change results. Pass
an existing, valid tsconfig, or remove the option.

### Imports through aliases and packages can change results

`react usages` lists callsites, stories and tests it missed before. It also reads
`.js` files that contain JSX, which it left out without a word. A scanned file, or
a barrel that an import reaches, is named in the new `incompleteFiles` when it
cannot be read or parsed, and on stderr by the CLI. In `analyzeProject()` a
target that does not parse keeps the `propTypes` that can still be read, as in
`reactUsages()`; the list was empty before. A target that the scan leaves out is
named only when prop types are asked for and none can be read.

`react usages`, `react analyze`, `react check` and the `assert-no-fetch` rule now
also take `.mjs` and `.cjs` files, by default and in a glob or path you pass.
Before, no such file was ever scanned.

`react check --assert-no-fetch` and the `assert-no-fetch` rule follow aliased
and packaged components, so they can report new violations. `fetches` lists
more calls. `./Button.client` is no longer read as `Button.tsx`, so
`require-storybook-stories` can newly report a `Button.tsx` that only that
import had covered. New
`react-render` edges can widen `dependents`, and test plans that name no
framework. Barrel files are
still not followed by `fetches`, `react analyze` and `react check`.

`tests plan vitest` and `tests plan playwright` can select fewer tests. A
component that a page renders through a barrel now counts only by the names the
page imports, as other imports from a barrel do. Before, a page that rendered
`Button` from `./ui` was also selected when `./ui/modal.tsx` changed. A plan
still selects the page when its names cannot be read, as with
`import * as Ui from "./ui"`, when the barrel has code of its own, or when the
changed file can act while it loads. A top-level call, class, `enum` or
assignment such as `Button.displayName = "Button"` counts, and so does an import
without names, such as `import "./modal.css"`, or a changed stylesheet.

A Playwright plan can also select more tests than before: a page that renders one
component of a barrel is now selected when a sibling that can act while it loads
changes. Vitest and Playwright plans from a diff compare the file with its old
version, so they also select that page when the patch only adds an import, or
removes top-level code. With `--changed-file` alone the old version is not known:
use `--diff` or `--base` for such a change. A Playwright plan can also newly warn
`playwright-backend-unreachable` for a backend file that is called only by a
component that no page renders.

### `resolve-check` can exit 1 for a missing worker script

`resolve-check` now checks each literal `new URL("./file", import.meta.url)`.
When it is written inside the call of a `Worker` or `SharedWorker` constructor
and the script does not exist, the URL is `unresolved` and the command exits 1
where it exited 0. `resolveCheck()` and the `resolveCheckDependencies` report
return `allResolve: false`. Correct the path or restore the script.

Only a path that starts with `./` or `../` can fail. Any other path, such as
`@/workers/resize.worker.ts` or `package/worker.js`, names a file beside the
module first, and then a tsconfig alias, a `baseUrl` path or a workspace package.
When none of them has the file, the URL is `unknown`: a file of an installed
package is not part of the project, and an alias of the bundler config is not
read. The dependency graph follows the same paths, so `dependents` and test plans
can list more files.

Any other missing URL target is `unknown` and does not fail. That includes a
worker URL that is stored first, as in
`const url = new URL("./gone.worker.ts", import.meta.url); new Worker(url)`. A
URL passed to a recognized file read or glob has no row, so a missing file there
is not reported.

The same URLs are now `resource` edges in the graph, so
[`forbidden-dependencies`](rules/forbidden-dependencies.md) can report a path
through one, and `check` can fail, also when nothing calls the function that
holds the URL. This affects an entry without `relationships`, which follows
every edge, and one that lists `resource`. Remove the reference, or set
`relationships` to the edges that the entry is about.

An entry without `relationships`, or one that lists `import` or
`import-require`, can also report a path through:

- a literal `require()` in a callback, a class method or a function that nothing
  calls;
- `import x = require("./file")`, also at the top level of a module.

`import type x = require("./file")` is a type import. An entry without
`relationships`, or one that lists `import` or `import-type`, can report a path
through it, unless `includeTypeImports` is `false`. The saved examples show
[the URLs](../test-cases/codebase-analysis/module-url-references/fixture/src) and
[the `require()` forms](../test-cases/codebase-analysis/literal-require-scopes/fixture/src).

### Nested tsconfig files now decide imports in graph queries

`dependencies`, `dependents`, `related` and `tests plan` now resolve each file
with the nearest `tsconfig.json` or `jsconfig.json` that covers it, also when
nothing refers to that config. Before, a nested config counted only in a
workspace package, in the folder of a configured test runner, or through
`references`. Without a change in your configuration:

- **Links can appear or disappear.** An alias of a nested config is now a link
  to a file. A link that resolved through the root config is gone when a nearer
  config has no such alias, or points it to another file. `tests plan` can then
  select other tests. This includes a nested config whose `extends` names a
  package that is not installed: it keeps its own files, so they no longer use
  the root aliases. Before an install, `dependents` and `tests plan` can then
  miss these links, with a `tsconfig-invalid-extends` warning and exit 0.
  Install the dependencies before you run them.
- **New diagnostics can appear.** A report can name a nested config that cannot
  be read or extended, or a folder whose configs leave a file undecided
  (`diagnostics`, or `warnings` in `tests plan`). A batched report of
  `analyzeProject()` names the same problems as its separate call. These
  diagnostics do not change the exit code.
- **Plans for native runners lose some warnings.** A plan for a framework that
  does not run JavaScript, such as `go` or `swift`, names a tsconfig problem only
  when its tests reach a TypeScript or JavaScript file, or when project `routes`
  cover one. A `cargo` plan names none.

`tsconfig_provenance` in a JSON report shows the config that each requested file
uses. To get a lost link back, declare the alias in the nested config, or extend
the config that has it. To force one resolver for the whole request, pass
`--tsconfig <file>` (`tsconfig` in the Node API). See
[monorepo resolution](../plugins/no-mistakes/skills/no-mistakes/references/monorepo-resolution.md).

### `${configDir}` in `baseUrl` is read

`no-mistakes queues check` and `no-mistakes check` can now exit 1 where they
exited 0. A tsconfig with `baseUrl: "${configDir}/src"`, its own or inherited
through `extends`, used to lose every import that needs that `baseUrl` when it
was passed with `--tsconfig`. Those imports now resolve, so a job without a
worker or a forbidden dependency behind one is found. So do `resolve-check` and
`dependents` with `--tsconfig`. Playwright checks and plans find route files and
selector wrappers behind such a `baseUrl`, also without `--tsconfig`.

With `checkExists`,
[`tsconfig-alias-folder-mapping`](rules/tsconfig-alias-folder-mapping.md) now
reports a bare alias that names a file without an extension, which TypeScript
cannot load.

Without `--tsconfig`, `server routes` reads the root `tsconfig.json` in the same
way. A router imported through such a `baseUrl` now gets its mount prefix:
`/api/admin/*` instead of `/admin/*`. Update a saved list or a filter that holds
the old route.

When you upgrade: fix the reported finding, or suppress it with a reason. The
[saved example](../crates/no-mistakes/fixtures/ts-resolver/load-tsconfig-expands-config-dir-in-base-url)
has such a shared config.

### A path that does not exist is an error, not an empty result

These calls exited 0, usually with an empty result. They now exit 2, and the
matching Node API calls reject:

- Any command whose `--root` is not a directory, and any Node API call whose
  `root` is not a directory — including `{ root: "" }`, which used the working
  directory before (omit `root` or pass `"."` instead).
- `dependents`, `dependencies`, `related`, `flow` and `import-usages` for a
  file that is neither on disk nor known to Git. A file deleted in an earlier
  Git commit does not stop `dependents`, `dependencies`, `related` or
  `import-usages`: they answer for the remaining files and emit a warning
  (`deleted-entrypoint` diagnostic or `warnings`, plus stderr). When Git history
  is shallow (such as a default `--depth=1` CI checkout) or Git cannot read the
  repository (for example, a container job without `safe.directory`), Git
  cannot tell earlier deletions from misspelled paths, so those four commands
  emit the neutral warning (`not on disk and not known to Git: deleted earlier
  or misspelled`) and answer for the remaining files. A path Git never knew
  stays exit 2 when full Git history is available. Outside a Git repository,
  only the disk can answer, so missing paths stay exit 2. `flow` and
  `import-usages` take only files and reject package names. Misspelled paths
  below dotted folders (such as `Acme.Web/Scv.cs`) are rejected, while
  domain-prefixed Go module paths (such as `github.com/nats-io/nats.go` or
  `gopkg.in/yaml.v3`) stay accepted.
- `dependents`, `dependencies --symbols`, `related` and `flow` for an export that
  the file does not have (unless another file still imports it, or the file
  uses `module.exports = name`).

```console
$ no-mistakes dependents scr/b.ts
error: not a file: scr/b.ts
$ no-mistakes dependents 'src/b.ts#nope'
error: src/b.ts exports no `nope`
$ no-mistakes check --root no-such-dir
error: invalid --root: root directory does not exist: no-such-dir
```

Correct the path or the name. For a function that is not exported (such as
`src/b.ts#helper`), pass `--relationship call` (Node: `relationships: ["call"]`).
A default export (such as `export default function Button()`) is addressed as
`src/b.ts#default`, not by its local name. A file that you deleted stays valid
while the index or `HEAD` has it, and package names stay valid for `dependents`,
`dependencies` and `related`. On a branch that is behind `origin/main`, a
two-dot `git diff --name-only origin/main` list can include files added on
`main` (which `HEAD`'s history does not have, causing exit 2 on a full clone);
pass `--diff-filter=d` to omit both those and deleted files (and to omit
deleted files for `flow`).

`ci impact`, `impacted-checks` and `tests plan` still exit 0 for such a file.
They name it in `warnings`, and on stderr for `--format paths`. If your script
fails on any warning, leave out files that an earlier commit deleted. For
`impacted-checks` and `tests plan` you can also pass the `--base` that still has
the file (which also includes the diff from that revision in the plan), or
ignore warnings of type `unknown-changed-file`.

### Node API functions reject options that they do not read

Several functions of the Node API accepted an option and then ignored it. Each
one now uses the option or, apart from the project options named below, rejects
its promise with the option's name, for example
``unknown field `depth` for `serverRouteList` ``. The same applies to the
options of a report in `analyzeProject()`. The
[option table](../plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md#options-each-function-reads)
lists what each function reads.

These options now have an effect, so a call that already passes them can return
a different result:

- `config` on `queues`, `queueEdges`, `queueRelated`, `serverRoutes`,
  `serverRouteList`, `serverRouteEdges`, `serverRouteRelated` and
  `serverContracts`. A file that does not exist rejects the call. Before, these
  functions always read the configuration that they discovered in `root`.
- `files` on `reactAnalyze`, `reactCheck` and `reactUsages`: the same input as
  `targets`.
- `roots` on `queueEdges`, `queueRelated` and `serverRouteList`: the same input
  as `files`.
- `files` next to `roots` on `serverRouteEdges`, `serverRouteRelated` and
  `serverContracts`: both lists are read. Before, `files` was ignored.

These options are still accepted without an effect, so that one project object
with `root`, `tsconfig` and `config` fits most functions that took it before:
`tsconfig` on `resolveConfig`, and `config` on `symbols` in list mode.
Exceptions: `postgresLockInventory` rejects `tsconfig`, and
`writePlanningImpactArtifacts` rejects `tsconfig` and `config`. The React
functions now read `tsconfig`; see
[Node React calls](#node-react-calls-use-tsconfig-and-reject-a-missing-or-invalid-file).

These options are rejected. Remove them; the result stays the same:

- `effort` everywhere except in `check`, `writeCheckBaseline` and `check` reports.
- `files`, `roots`, `targets`, `filters`, `depth`, `direction`, `target`, `include`
  and `assertNoFetch` on a function that has no use for them, such as `files` on
  `queueCheck` or `check`, and `depth` on `reactAnalyze`.
- `includeDiagnostics` on functions that do not read it (such as `queueEdges`
  or `reactUsages`), and `check` flags (`only`, `skip`, `base`,
  `includeSuppressed`, etc.) on functions that are not checks.
- `timings` and `allowGrowth` on a `check` report in `analyzeProject()`.
- `files` on `playwrightCheck` and `playwrightEdges`; `assertUniqueTestIds` and
  `assertUniqueHtmlIds` on every Playwright function except `playwrightCheck`.
- `symbol` on `symbols` in list mode; `kinds` and `include` in signature-impact
  mode.
- The inputs of another infra function, such as `address` on `infraOutputs`.
- `plan` next to `planJson`. `planJson` was used, so remove `plan`.
- Unknown keys in `postgresLockInventory` (including `tsconfig`),
  `writePlanningImpactArtifacts` (including `tsconfig` and `config`), and the
  sources and resolved imports of `parsePostgresSql` and
  `extractExecutedPostgresSql`.

The `.d.ts` types changed in the same way. `ProjectOptions` keeps `root`,
`tsconfig`, `config` and `filters`; use the type of the function for the others,
such as `QueueEdgesOptions` or `ReactAnalyzeOptions`. `PlaywrightOptions` and
`InfraOptions` keep only what all functions of the group read. `SymbolsOptions`,
`QueueRelatedOptions`, `TestsWhyOptions` and `TestsPlanDocumentOptions` are now
union types, so an interface cannot extend them any more; use a type alias with
`&`. A wrapper that passes `mode: SymbolsMode` as a variable to `symbols` must
choose the mode first, because each mode has its own options.

`no-mistakes queues edges`, `queues related` and every `server` subcommand accept
`--config <path>`. No CLI option is newly rejected.

### Playwright selector rules read more values and report uncertain ones

[Playwright coverage](rules/playwright-coverage.md),
[unique test ids](rules/playwright-unique-test-ids.md) and
[unique HTML ids](rules/playwright-unique-html-ids.md) can now fail where they
passed. They also read:

- a constant at the top of a file, and one written in backticks
- a member of an object map: `IDS.save`, `IDS[KEY]` or `const { save } = IDS`
- a direct call of a helper, and what a helper returns inside `switch`, a loop
  or `try`
- a name exported with `export { NAME }`
- a `let` that is set outside a direct `if` or `switch`, as in
  `let id; try { id = "save" } catch {}`

Give the element a locator or its own id, as for any other value.

Inside a function or block, a write that always runs now starts the name again
from what it gives. After `let id = "draft"; id = "final"`, only `final` is read,
so a test plan no longer selects a spec that looks for `draft`. A string stays
when the name may keep it, as in the head of a loop, or when the new value is
made from it, as in `id += "-x"`, where it is uncertain.

An element may never get one of several results of a call with parameters, a
member picked by an imported key, or the first value of a name at the top of a
module that something writes. Such a value is now reported as unanalyzable, also
at `effort: max`. The first message is from the coverage rule, the second from
the two unique rules:

```text
selector [data-testid="row-empty"] is not covered by a Playwright locator, but this is unanalyzable: a call, a computed key or a later write decides whether the element gets this value; use a literal or a constant
selector [data-testid="row-empty"] may be duplicated, but this is unanalyzable: a call, a computed key or a later write decides whether the element gets this value; use a literal or a constant
```

Use a literal, or set `options.unanalyzable` to `advise` or `ignore`. Some of
these values were ordinary findings before. A constant that a prop or parameter
of the same name shadows is no longer read. A baseline keyed on a target such as
`{makeId()}` needs updating.

`playwright check` without any flag exits 1 for an uncovered selector, so a value
that is newly read, also an uncertain one, can make it fail where it passed.
`--assert-unique-test-ids` and `--assert-unique-html-ids` read the same values.
They can list more repeats in `duplicateSelectors` and exit 1
where they exited 0. An uncertain repeat is in `possibleDuplicateSelectors`
instead. They exit 0 for it, where some of them exited 1.

### `tsconfig-alias-folder-mapping` reads `baseDir` from the repository root

The rule now compares the folder that a `paths` target names, not its text. An
entry for a tsconfig in a subfolder can have a `baseDir` that is relative to
that tsconfig. Such an entry passed before; now `no-mistakes check` exits 1,
although the alias is right.

```yaml
- rule: tsconfig-alias-folder-mapping
  scope: repository
  options:
    tsconfig: web/tsconfig.json
    baseDir: . # change to: web
    mappings:
      - { prefix: "@", root: "" }
```

```json
{ "compilerOptions": { "paths": { "@/*": ["./*"] } } }
```

Set `baseDir` to the path from the repository root, here `web`, and keep the
target. In the same way, `baseDir: src` becomes `web/src` when the code is in
`web/src`. The finding names the value to set. Make this change in the same step
as the upgrade: the old version reports the new value, and the new version
reports the old one.

An entry can also have an alias that leads out of the tsconfig's folder, such as
`@shared` at `../shared/src/index.ts`. A new `baseDir` would break that alias. The
finding then names a `root` for the other mapping, such as
`root: web/src for @app`. Leave `baseDir` as it is.

When the folders on disk do not show which side is wrong, the finding also
proposes another target. When a mapped folder exists only where the old value
leads, the alias itself is wrong, and only the right target is proposed.

When `baseUrl` names another folder than that of the tsconfig, the old `baseDir`
was relative to `baseUrl`. The finding names both ways out: another target, or
the value to set if the alias is right. For `baseUrl: ./src` in
`web/tsconfig.json` with `baseDir: .`, that is `web/src`.

The rule can also report wrong targets that it missed before. Correct the target
in these cases:

- A nested tsconfig names a repository path, such as `web/src/api/*` in
  `web/tsconfig.json` without a `baseUrl`. TypeScript reads it as
  `web/web/src/api/*`.
- A bare alias such as `@api` leads outside the folder of its mapping or, with
  `checkExists`, to nothing on disk.
- A target that starts with `./` or `../` belongs to a mapping with another
  prefix.

See the
[rule](rules/tsconfig-alias-folder-mapping.md).

### A project root that is a glob stops the run

A project `root` is one folder. A root that holds `*`, `?`, `[`, `]`, `{` or
`}` and names no existing folder, such as `apps/*`, now makes every command
that reads the configuration exit 2. The error names the file, the line and the
project. Such a root used to work in part, for example for full-suite triggers
in `tests plan` and for queue globs.

When you upgrade: add one project for each folder, and name each of them where
the old one was named, in rules and triggers. A folder such as `apps/[tenant]`
that exists is still accepted. See the
[saved example](../fixtures/config/glob-project-roots/star.yml).

### Rule entries that never run and invalid options stop the run

Commands that read the configuration now exit 2 where they exited 0 or 1. The
error names the file, the line and the entry.

- **`has no target, so it never runs`**: an enabled entry has no
  `scope: repository`, no declared project and no `tests` selector that its rule
  takes a target from. `assert-no-fetch` needs no target. Add one of them; the
  rule then runs and can report findings for the first time. To keep it off, set
  `enabled: false`.
- **``sets `tests.<runner>`, which this rule never reads``**: delete the
  selector. It selected nothing. The
  [rules reference](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md#targets)
  lists the runners that each rule reads.
- **`invalid options for rule`**: options that turned an assertion off without
  a message are errors. Examples are an unknown key inside an option, a name
  that points at nothing, an invalid runner project glob, and a duplicate key
  in a JSONC file. Correct the option that the error names.
- **An invalid glob in `tests.dotnet.projects`**: `include` and `exclude` of
  each project are checked. Before, the project was dropped without a message.
  Correct the glob.
- **`test-no-duplicate-bodies requires a rule-level include`**: an enabled
  entry without `include` now stops every command that reads the
  configuration. Before, it stopped only a `check` that ran the rule. Add
  `include`, or set `enabled: false`.
- The same now holds for a `test-no-skips` entry without a rule-level
  `include`, and for a `require-storybook-stories` entry that does not name
  exactly one project or that also sets `scope`. Add `include`, or list one name
  in `projects` and remove `scope`.
- **An unknown key under `reactTraits`** was ignored and now stops every command
  that reads the configuration. Keep only `frontendRoot` and `assertNoFetch`.

In the Node API, `check()` rejects these configurations, and
`extractExecutedPostgresSql` rejects an unknown key in a `trustedSqlTags` entry,
such as `note` in `{ module: "@example/db", name: "sql", note: "x" }`. Keep only
`module` and `name`.

`integration-test-no-mocks` now also runs for an entry that sets only
`tests.vitest` or `tests.playwright`, so it can report findings for the first
time. An `assert-no-fetch` entry gives a warning while
`reactTraits.assertNoFetch` is off, and so does a Vitest or Playwright project
name that cannot be found. Warnings do not change the exit code.

### `check` finds more unused and misplaced disable comments

`check` now reads disable comments with the grammar of the file's language. A
comment behind an apostrophe in JSX text, a Rust lifetime or a private method
now works. The audit reports a comment that suppresses nothing, or that cannot
work where it stands, in places it could not read before. `check` can then exit
1 where it exited 0:

- With `reportUnusedDisableDirectives: report`, each such comment is a blocking
  finding.
- With `baselineRatchet`, each new advisory is missing from the baseline. A
  baseline row also fails as stale when its advisory is no longer reported: a
  finding that a comment now hides, an unused-comment report for a comment that
  now works, or an "unknown rule" report for an `eslint-plugin-no-mistakes`
  rule, whose comments ESLint owns.
- In a comma-separated list, each name after the first now gets its own result when
  neither tool has it or only `check` has it. Before, a list had one result, for
  its first name.
- With `reportUnusedDisableDirectives: ignore`, `check` still reports a
  misspelled rule name in a comment that it could not read before. This is an
  advisory, so it fails only with `baselineRatchet`.
- `github-actions-job-timeouts` at effort `low` relies on
  `github-actions-step-timeouts`. If a comment that `check` could not read before
  suppresses the second rule in a workflow, the first now runs at effort `max`
  and can report steps that it left to the second.

Move, correct or remove the comments that `check` names, and fix the reported
steps. Then run `no-mistakes check --write-baseline` to drop the stale rows, and
commit the reviewed baseline.

The Node API `postgresIdempotentInsert()` reads the disable comments in the SQL
that it is given in the same way, so its findings can change too.

### `unique-exports` follows imported names

With `reportUnusedDisableDirectives: report` or a saved baseline,
`no-mistakes check` can now exit 1 where it exited 0.
[`unique-exports`](rules/unique-exports.md) no longer reports an import that is
exported again unchanged, nor a CommonJS name that no checked file reads. Delete
a `unique-exports` disable comment that the audit flags, and prune stale
baseline entries with `--write-baseline`. An imported type that is exported
again now counts as a type, so it can be a new duplicate of a type with the same
name. Two files with `export * as api from` are a new duplicate when one of them
names a module with exports of its own and the other a module that only holds
`export * from` a third. A CommonJS name also counts when it is read through an
alias that does not resolve or through a `require` that a helper makes.

### Npgsql named parameters are read in C# SQL

`no-mistakes check` with a saved baseline can now exit 1 with no change in the
project. `@name` and `:name` are read as parameters, so a keyed `UPDATE` or
`DELETE` is no longer reported. This changes `postgres-bounded-statements`,
`postgres-explicit-columns`, `postgres-no-offset` and
`postgres-no-transformed-uuid-predicates`. The baseline key of a finding comes
from the SQL text, so an entry for C# SQL with a named parameter shows as one
new and one stale entry.

When you upgrade: run `no-mistakes check --write-baseline --allow-growth` with
your CI settings, review the difference and commit the baseline.

### Queue edges cover every queue of a definition file

The queue dependency graph now records every queue that a definition file
creates, where it recorded only the first.
[Forbidden dependencies](rules/forbidden-dependencies.md) follows queue edges
when `relationships` is omitted, so `check` can exit 1 where it exited 0. It now
reports real dependencies that used to be missed: through the later queues of a
file, through a queue created in `export default`, through
`addBulk(ids.map(...))`, and through a second processors module in one worker
file, also when a call adds that module to a member of a registry, as in
`Object.assign(registry.jobs, sms)`. It also reads a queue that is wrapped in
`satisfies`, parentheses or `<T>`, which gave no queue edge before. When two
definition files create a queue of the same name, its worker is now linked to
both files. Before, only one of them counted, so a producer of the other one
reached no worker. For such a
real dependency, remove it, or allow it with a reason: an `exceptions` entry of
the rule, or `no-mistakes-disable-file forbidden-dependencies -- <reason>` in
the file the finding starts from.

`check` can also exit 0 where it exited 1, because a wrong link between a queue
and a worker is gone. A queue created in `export default` was not recorded, so
its producer counted for the other queues of the file and reached their workers.
It now reaches its own worker only, and none when its name cannot be read, as in
`createQueue(NAMES.emails)`.

It can also report a module that the producer never runs. An import that does
not show which queue it is, such as a `let` or a wrapped queue, counts for every
queue of its file. A worker whose handler does not show its processors module,
such as an imported one, counts for every processors module of its file. Import
a `const` queue that the definition file exports,
define the queues in separate files, or set `relationships` on the rule to a
list without `queue`, such as `[import]`.

A module that a call gets, or that the called function uses, also counts for a
worker whose handler uses a member the call gets: after
`startPolling(sms, context.redis)`, or `connectSms(context.redis)` where
`connectSms` uses `sms`, a handler that uses `context.redis` is linked to `sms`.
When `context` is not a `const` object literal, so is a handler that uses any
member of it. This needs a handler that already shows a processors module of its
own. Separate queue files do not change this. Put those workers in separate
files, or leave `queue` out of `relationships`.

A wrapped factory call that is passed to another call, as in
`traced(createQueue("emails") as Queue)`, is still not read.

The id of a job node changes in one case: two queues of one file both add and
handle a job of the same name. Each queue then has its own job node. Its id
names the queue, as in `queues.ts#emails:cleanup`, and its JSON entry in
`dependencies`, `dependents`, `related` and `flow` gains `queueName`. The root
`queues.ts#cleanup` still finds both. All other job nodes are unchanged. The
[saved example](../test-cases/codebase-analysis/queue-worker-processors/shared-job-both-queues)
shows the case.

### Findings that moved need their disable comments and baseline rows updated

Many findings now point at the line to edit instead of line 1 or a file that
does not hold the problem. A disable comment at the old place no longer hides
such a finding, so `no-mistakes check` can exit 1 where it exited 0. The
comment itself is then reported as unused. A baseline row of a moved advisory
finding no longer matches: the finding counts as new and the row as stale.

These findings moved to another line of the same file:

| Rule                                     | Reported at                          |
| ---------------------------------------- | ------------------------------------ |
| `config-path-references`                 | the path value                       |
| `finite-set-consistency` (`minSize`)     | the declaration of the set           |
| `forbidden-workspace-closure`            | the dependency key in `package.json` |
| `package-json-nested-workspace-coverage` | the workspace entry                  |
| `package-json-registry-only`             | the dependency key                   |
| `package-json-required-fields`           | the field with the wrong value       |
| `playwright-coverage`                    | the selector                         |
| `workspace-package-cycles`               | the dependency key                   |

Stale, malformed and reasonless entries of these rules moved to the entry in
the config file or the baseline file that holds it:

- `complexity`, `crap`, `markdown-reachability` and `markdown-structure-budget`
- `dependency-license-policy`, `dynamodb-access-budgets`,
  `forbidden-workspace-closure` (`cargo.allow`), `pnpm-release-age-policy`,
  `require-storybook-stories` and `tsconfig-file-coverage`
- `github-actions-job-timeouts`, `github-actions-step-timeouts`,
  `github-actions-test-timeout-literals`, `markdown-eval-tests` and
  `workflow-topology-policy`
- `postgres-array-columns`, `postgres-bounded-statements`,
  `postgres-column-check-constraints`, `postgres-column-naming`,
  `postgres-column-requires-trigger`, `postgres-duplicate-function-body`,
  `postgres-finite-text-columns`, `postgres-fk-index`,
  `postgres-key-column-types`, `postgres-no-add-column`,
  `postgres-object-naming`, `postgres-polymorphic-target`,
  `postgres-redundant-index`, `postgres-relational-storage`,
  `postgres-required-comments`, `postgres-required-predicates`,
  `postgres-status-with-lifecycle-timestamps` and `postgres-table-shape`

Three other findings moved to the line of their own entry too:

- `crap`: a `scope.paths` entry that matches no file. It was reported at the
  missing file. A custom `message` now stands before the problem and no longer
  replaces it.
- `postgres-catalog-counts`: a baseline shape that is no longer configured. It was
  reported at line 1 of the schema catalog.
- `pnpm-release-age-policy`: a stale, invalid or duplicate selector in
  `temporaryGroups`. It was reported at the group.

To update, run `no-mistakes check` and move each comment that it reports as
unused to the new line of the finding. For an entry in the config, put
`no-mistakes-disable-next-line <rule>` above the entry, or remove the entry.
JSON takes no comment. For `complexity`, `crap`, `markdown-reachability` and
`markdown-structure-budget`, a `no-mistakes-disable-file` comment in the file
that an entry names still hides its stale entry. It does not hide the
`scope.paths` finding of `crap`: correct or remove that path, or put
`no-mistakes-disable-next-line crap` above it in the config. Then run the same
check with `--write-baseline`, review the diff and commit it.

Code that reads the JSON or N-API report must also handle these changes:

- The `target` of a stale `cargo.allow` permission of
  `forbidden-workspace-closure` names the package. It was
  `stale <kind> permission: <dependency>` and is now
  `stale <kind> permission: <package> -> <dependency>`.
- When an `allow` entry of `postgres-array-columns` cannot excuse a type, the
  `target` of that finding is the entry as you wrote it. It was the column.
- Invalid entries of `pnpm-release-age-policy` that shared one location, and so
  appeared as one finding, now appear one by one.
- `file` is an absolute path when the finding is in a config that `--config`
  names outside the root.

Many messages were reworded too. Rows with a current fingerprint do not depend
on the message. Rows from before fingerprints left out the message, never
rewritten since, do: they become stale for every reworded advisory finding,
and `--write-baseline` updates them as well.

The saved examples show [entries in the config](../test-cases/finding-advice/split-config),
[keys in manifests](../test-cases/finding-advice/manifest-lines) and
[entries of disabled files](../test-cases/finding-advice/disabled-files).

### Each unread helper call gets its own lock-reason advisory

[`postgres-lock-reason`](rules/postgres-lock-reason.md#helpers-that-take-an-executor)
no longer advises on a call to a helper it has read. A call whose SQL it could
not read now gets an advisory of its own, also when it is not the first such
call of its transaction. `no-mistakes check` can therefore exit 1 where it
previously exited 0.

This includes calls that had none before even as the only call of their
transaction: a method that cannot be followed, such as `repo.claim(id, query)`
or `adapter.lock(query)`, and an options argument such as `save({ query })`. A
library function of `importSpecifier` keeps one when another argument can be SQL
text, such as `one(query, buildSql(id))`.

When you upgrade with a saved baseline, each such call is a new entry. Make its
SQL readable, or accept it with `--write-baseline --allow-growth`.

A `no-mistakes-disable` comment above a call that is now silent is unused: remove
it. With `reportUnusedDisableDirectives: report`, leaving it fails the run. A
later call with its own advisory needs its own comment.

[`postgres-lock-inventory`](rules/postgres-lock-inventory.md) can list one more
lock: a helper that starts a transaction callback is now followed when an option
beside `query` is a template, a call or a spread, as in
``transaction({ query, label: `job ${id}` }, async (tx) => { ... })``. Review the
lock and add it to the baseline.

### `${configDir}` in `paths` is read for the loaded config

`no-mistakes queues check` and `no-mistakes check` can now exit 1 where they
previously exited 0. An alias with
[`${configDir}`](ast-analysis.md#module-graphs) in a shared base config, or in
a config passed with `--tsconfig`, had no edge. The same applies to
`import.meta.glob` aliases under `baseUrl`. These imports are followed now, so
a check can report what was behind them and test plans can select more tests.
Server routes mounted through such an import get their mount prefix.

A value of `files`, `include` or `exclude` in a shared base that uses
`${configDir}` now starts at the package too. A plain value still starts at the
folder of the base config. A shared file can move from the root config to a
package's config, and its aliases then name other files.

Fix the new findings, or review them into the baseline where the check has one.
The [saved example](../test-cases/server-ast-routes/config-dir-alias/fixture/shared)
gets a route prefix and an unmatched queue producer.

### Batched `analyzeProject()` reports can fail where they passed

A batch now returns what the separate calls return. A caller can fail after an
upgrade without a change in the project.

- **A file that does not parse.** `analyzeProject()` can reject when `check`
  shares a batch with a queue or React report. Before, `check` could narrow the
  files that these reports read, so they returned empty or partial results
  without a warning. The batch now rejects with the name of the file, and the
  `check` result is lost with it. `filters` on the queue report do not avoid
  this. Fix the file, or ask for the report in its own call:

  ```js
  const findings = await check({ root });
  const edges = await queueEdges({ root }); // skips the file that does not parse
  ```

  A separate React call also rejects if it reads that file; `targets` that leave
  the file out avoid this.

- **Queue reports.** `queueCheck` and `queues` now return the
  [`empty-glob`](cli/queues-check.md#queue-globs-that-match-nothing) finding.
  Correct the glob in the file and line it names, or remove it. A queue report
  next to `check` also returns the rows that it left out.
- **Other reports.** Server reports no longer list routes under
  `filesystem.skipDirectories`. `forbidden-dependencies` reports one finding for
  each import, also next to `flow` or `effects`. A `tsconfig` or `config` on the
  request no longer rejects the batch, and a single `dependencies`, `dependents`
  or `related` report accepts `config`.

CLI commands do not change.

### `extends` packages give their path aliases

`check`, `queues check`, `resolve-check` and `playwright check` can exit 1 where
they exited 0. A `tsconfig.json` that extends an installed npm package now gets
the package's `paths` and `baseUrl`:

- with `--tsconfig`;
- without it in `resolve-check`, `exports-of` (the target of a re-export), the
  `server` commands, Playwright analysis with its selector wrappers, test
  discovery, `tsconfig-alias-folder-mapping`, and the Postgres rules when
  `importSpecifier` is an alias.

So more imports resolve and more can be checked. The import graph, as in
`dependencies`, already read such a package without `--tsconfig`. New there are a
linked package, a package's `exports` map and a dot in the name
(`expo/tsconfig.base`).

`resolve-check` now judges imports through the package's aliases. When the package
has `"@app/*": ["${configDir}/src/*"]` and `src/gone.ts` does not exist, an import
of `@app/gone` was `external` and is now `MISSING`. The command then exits 1, and
`resolveCheck()` and the `resolveCheckDependencies` report return
`allResolve: false`. Restore the file or correct the import. A catch-all alias
(`"*"`) in the package makes installed packages such as `react` `MISSING` too, as
it already did in the project's own config. Write `paths` without it in the
project; they replace the package's.

With `--tsconfig` and in the analyses named above, an alias can also stop
resolving, as in TypeScript. Most reports then leave the link out without a
message. `resolve-check` shows the import: as `MISSING`, with exit 1, when an alias
still matches it, and otherwise as `external`. `playwright check` can exit 1,
because a selector that a test uses only through a lost wrapper counts as
uncovered. Two things cause this:

- **A later package replaces your `paths`.** In an `extends` array, a package
  with `paths` replaces those of the entries before it. With
  `["./local.json", "@acme/tsconfig"]`, the aliases of `local.json` are gone. Put
  the config with your `paths` last. When you need both sets, write them together
  in the project's own `paths`.
- **A package's `baseUrl` moves your own `paths`.** Relative targets in the
  project's `paths` now start at that `baseUrl`, which can be the package's
  folder. Set `baseUrl` in the project, such as `"baseUrl": "."`.

A config in a linked package is also read from the folder it really is in, as
TypeScript does, so its relative values can name other files than before. Write
them relative to that folder, or with `${configDir}`.

When you upgrade: install the dependencies before the check, then fix what it
reports.

### Some findings move to the line a comment can suppress

These findings used to name a line where the documented suppression comment
did not work. A comment placed at the old line no longer covers them, so
`no-mistakes check` can exit 1 with unchanged code:

- [`github-actions-job-timeouts`](rules/github-actions-job-timeouts.md): a step
  finding is on the step's own `timeout-minutes`, not on the first one in the
  file.
- [`postgres-fk-index`](rules/postgres-fk-index.md) and
  [`postgres-require-fk-on-delete`](rules/postgres-require-fk-on-delete.md): a
  `FOREIGN KEY` clause in `CREATE TABLE` is reported on its own line, not on the
  first line of the statement. `fk-index-allow` on the first line still covers
  the clause, and one on the clause now covers the key too. When
  `allowedColumns` lists the same column, that entry is then reported as stale:
  remove the entry that the finding names.
- [`vitest-ci-path-coverage`](rules/vitest-ci-path-coverage.md): when no
  workflow has a path filter, the finding is in the no-mistakes config file, not
  in `.github/workflows`.

A saved baseline holds the old place of the job timeout and Vitest findings. Run
`no-mistakes check --write-baseline --allow-growth` once and review the change;
the moved findings count as new entries.

[`package-json-nested-workspace-coverage`](rules/package-json-nested-workspace-coverage.md)
now reports a `package.json` that cannot be parsed in or below a reported root:
one that `roots` selects and that `include`, `exclude` and `projects` do not
leave out. It used to skip the file. Leave out a template with the rule entry's
`exclude`.

The [saved example](../fixtures/check/documented-suppressions/suppressed) shows
where each comment goes.

### Baseline and allowlist rows for deleted files fail `check`

`no-mistakes check` can now exit 1 where it exited 0, without a change in the
configuration:

- A `complexity` or `crap` row whose file was deleted is a finding of that rule.
  This covers `baselineFile`, `fileTotals` and inline `exceptions`, whatever
  `reportUnusedAllowEntries` says.
- A `duplication` row in `baselineFile` whose file was deleted, or whose clone
  is gone, is reported as `unused-allow-entry`. So is an `allowlist` path of
  `test-no-retries` or `playwright-no-serial` whose file was deleted. These fail
  with `reportUnusedAllowEntries: report`, and with `baselineRatchet`, because
  the new advisory is not in its baseline.
- A `duplication` row in `baselineFile` is also reported when its clone still
  exists but a disable comment hides it. Remove the row or the comment.
- An inline `duplication` `exceptions` entry for a deleted file is reported even
  when a source file outside `include` keeps the scan incomplete.

The file of a `complexity`, `crap` or `duplication` row, and of an inline
`coverage-patch` exception, is a path and not a glob. An entry for a deleted
`app/users/[id]/page.tsx` is therefore reported too.

Each finding names the file and the line of the row. Delete that row, or correct
its path if the file was renamed. The
[saved example](../test-cases/check/deleted-exception-files/fixture) has one row
of each kind.

Without Git, every file missing from disk counts as deleted. In an unpacked
archive or a container image, run `check` on a full copy and keep the row. Two
`duplication` entries that check the same files need
[separate baseline files](../plugins/no-mistakes/skills/no-mistakes/references/rules/duplication.md#stale-exceptions).

`baselineRatchet` rows written by an earlier version stay valid, except the rows
of [findings that moved](#findings-that-moved-need-their-disable-comments-and-baseline-rows-updated).
Run `no-mistakes check --write-baseline` once, and commit the reviewed file, so that
a row notices when the SQL in a variable changes, also behind a `const` alias at
low effort, or when a finding about a whole file is about something else. For
example, a refreshed row for an unapproved Cargo dependency on `mail` no longer
covers one on `queue`. This also holds for the job
edges, secrets and events of `workflow-topology-policy` and the entries of
`package-json-nested-workspace-coverage`, whose findings now have a `target`. An
earlier version does not read the new rows, so
upgrade every machine and CI job first.

Some of these findings list several entries, such as `missing nested workspace
entries: a, b`. With a refreshed row, a change of the list is a new finding, also
when you fix only `a`. Accept the shorter list with
`no-mistakes check --write-baseline --allow-growth`, and review the change.

### Jest `projects` gaps can fail strict planning

With `testPlan.unresolvedConfig: error`, `no-mistakes tests plan` (Jest or all
frameworks), `testsPlan()`, `no-mistakes impacted-checks` and `impactedChecks()`
can now fail where they previously passed, without a configuration change. So
can `tests plan --unresolved-config error` and the `unresolvedConfig: 'error'`
option of `testsPlan()`; `impacted-checks` has no such override. `tests plan`
exits 2. A plan reports these gaps:

- A config listed in `projects` has its own `projects`, which Jest ignores. List
  it in `tests.jest.configs`. See the
  [saved example](../fixtures/test-plan/jest-project-forms/nested-projects-lost).
- An inline project's `rootDir`, relative or `<rootDir>/…`, names no folder with
  a file. Correct the path or remove the project. A `rootDir` that names a
  [file](../fixtures/test-plan/jest-project-forms/root-dir-file) is such a gap
  too. See the
  [relative](../fixtures/test-plan/jest-project-forms/missing-root-dir) and
  [`<rootDir>`](../fixtures/test-plan/jest-project-forms/missing-root-dir-token)
  examples.
- A config in a package folder has `projects: ['<rootDir>']` and is not the
  folder's default config, so its printed command cannot run it from the plan
  root. Remove `projects` from it. See the
  [saved example](../fixtures/test-plan/jest-project-forms/lone-own-folder-in-package).

### Vitest configs that cannot be fully read are reported

Vitest configs exported through `mergeConfig` or a callback with parameters are
now read, and a config that is not fully static is reported instead of ignored.
With no change to the repository's configuration:

- `check` can list the config under `incomplete` and exit 1, when a rule or
  integration suite needs its projects.
- `check` can report more, because more projects and tests are known. This can
  happen for `vitest-project-mapping`, `vitest-ci-path-coverage`,
  `test-no-unmocked-dynamic-imports`, for `forbidden-calls` and
  `test-no-live-repository-scan` with a `vitest` root, for
  `integration-test-no-mocks` with `tests.vitest`, and for integration suites.
- With `testPlan.unresolvedConfig: error`, `tests plan vitest` and
  `impacted-checks` can start to fail, whatever files changed. With the default
  `warn` they add a `test-config-fallback` warning and set `fallback_triggered`.
- `tests plan vitest` can select more tests: when a part of a config that can add
  tests is not read, the tests that Vitest's default `include` matches stay planned.

Write the config in one of the
[forms that are read](../plugins/no-mistakes/skills/no-mistakes/references/tests.md#vitest-config-forms).
If that is not possible, declare the projects in `tests.vitest.projects`, each
with an `include`, so that a rule no longer depends on the config:

- set `explicitProjectsOnly: true` on `vitest-project-mapping` and
  `vitest-ci-path-coverage`;
- name only declared projects in the `vitest` roots of `forbidden-calls` and
  `test-no-live-repository-scan`, and in `tests.vitest` of
  `integration-test-no-mocks`;
- give each project with `integration_suites` its own `include`.

`test-no-unmocked-dynamic-imports` needs the setup files of the config, so only a
config that can be read clears it.

The [saved examples](../fixtures/test-plan/vitest-config-packages) show packages
that are not read next to one that is.

### ESLint presets report more

`react-no-nullish-react-node` in `configs.recommended`, and
`test-no-shared-state` and `playwright-assertion-timeout-cap` in
`configs.strict`, report cases they missed, so a lint run that passed can fail.
Fix the new reports. The
[plugin changelog](../packages/eslint-plugin-no-mistakes/CHANGELOG.md#breaking-changes)
lists them.

### A repeated name no longer links two Rust or Go packages

[`no-mistakes dead-exports`](cli/dead-exports.md) can now exit 1 where it exited 0. This affects repositories with several Rust or Go packages that repeat a name. A shared name no longer links two packages that cannot use each other, so
an export that only such a link kept alive is now reported.

A package can also compile a file from the folder of another one, with
`include!`, `#[path]` or a manifest target. Those files link to that package,
also to an item that its crate root re-exports. Where the path or the re-export
cannot be followed, there is no link, and the reports say so:

- `dead-exports` marks an export that the file could use with `uncertain: true`,
  beside `referenced: false`. It does not count in `anyDead` or change the exit
  code. A script that deletes unused exports must skip these names.
- `dead-exports` and `call-sites` can be `partial: true`, with the new reason
  `unread-include`: the named code may hold one more use or caller, so do not
  read an empty or short list as complete. `symbols --mode signature-impact` has
  a warning of that type.
- `dependencies` and `dependents` report the new diagnostic kind
  `unread-rust-include`: a link may be missing from the list.

Open the file that the report names, or write its path as a literal. TypeScript
code that handles every reason or diagnostic kind needs the two new cases, or it
can stop compiling.

[`forbidden-dependencies`](rules/forbidden-dependencies.md) follows the same
links, so `check` can newly fail when a file is compiled into a package that has
the forbidden file. In the
[saved example](../test-cases/codebase-analysis/borrowed-rust-files), `kit` then
reaches `crates/host/src/helper.rs`. Remove the use, or allow the file under
`exceptions`. A finding that only a repeated name caused goes away.

When you upgrade: remove the export. A few rare forms are neither read nor
reported, such as a target that a build generates; keep an export that is used
that way. [Names that repeat](graph-edges.md#names-that-repeat) lists them.

### A conditionally removed .NET file is unanalyzable with several target frameworks

[`production-exports-only-used-by-tests`](rules/production-exports-only-used-by-tests.md)
can now make `check` exit 1 where it exited 0. This affects repositories that
run the rule with the .NET SDK installed, on a project with `TargetFrameworks`
and a `<Compile Remove>` under a condition. The rule cannot tell whether the
file is built, so it reports the file as unanalyzable, as it already did without
the SDK. While such a file is there, the rule holds back its other findings for
that project and for the public exports of the projects it references.

When you upgrade: make the removal unconditional, or set the rule's
`unanalyzable` option to `advise` or `ignore`. With `ignore`, nothing says that
findings are held back. See the
[saved example](../fixtures/test-plan/dotnet-uncertain-members/removed).

## Checks that can start reporting

Review each new finding: fix it, or suppress it with a reason.

### PostgreSQL

- [`postgres-fk-index`](rules/postgres-fk-index.md) and
  [`postgres-constraint-validate`](rules/postgres-constraint-validate.md) now
  judge the schema that is left after all migrations. A later `DROP INDEX` or
  `DROP CONSTRAINT` that removes the last index of a foreign key is reported at
  that statement. So is a constraint that is added again as `NOT VALID` and never
  validated. A guarded drop, or one whose name a template fills in, such as
  `EXECUTE format('DROP INDEX %I', name)`, gives an advisory, or a finding with
  `unanalyzable: report`. An `allowedColumns` or `allowedTables` entry is stale,
  and fails the check, when its table, column or key is dropped or when an index
  is now found for the key: remove it. A `DROP COLUMN` can remove an index in the
  same way. A `VALIDATE CONSTRAINT` that only a rollback runs, such as one after
  `-- migrate:down`, no longer counts for an add that a deployment runs: validate
  the constraint in a forward migration. The saved examples show
  [a stale entry after a rename](../test-cases/rules/postgres-fk-index/fixture/allowed-found-index/migrations/002_rename.sql)
  and [a rollback that validates](../test-cases/rules/postgres-constraint-validate/fixture/rollback-validate/migrations/002_checks.sql).
- [`postgres-idempotent-insert`](rules/postgres-idempotent-insert.md) reads a
  column list such as `SET (a, b) = (...)` one column at a time, and accepts
  values built from constants and `EXCLUDED` columns with common functions,
  casts and arithmetic. It now reports a negated stored value, a negated
  conflict column, any negated `EXCLUDED` column under `ON CONFLICT ON
  CONSTRAINT`, and a generated key, arbiter or trigger column or a volatile call
  anywhere in a column list. The `volatility` verdict of
  `--include-sql-verdicts` reads such a list in the same way. With
  `checkConvergence: false`, a volatile call inside an expression, such as
  `now() + interval '1 day'`, is now reported too. Compute the value once and
  take it from `EXCLUDED`, or suppress the finding with a reason.
- SQL from an imported helper that takes SQL fragments or a destructured
  parameter is now read, and so are the queries of a client typed as
  `PoolClient | null`, `| undefined` or `| void`. Rules such as
  [`postgres-no-offset`](rules/postgres-no-offset.md) can report in them for the
  first time.
  [`postgres-lock-inventory`](rules/postgres-lock-inventory.md) lists their
  locks, which a saved baseline does not have yet, and reports the old
  `executor SQL could not be resolved` entries as stale. Review them and update
  the baseline.
- [`postgres-lock-ordering`](rules/postgres-lock-ordering.md) now judges a
  `FOR UPDATE` query inside an `UPDATE`, `DELETE` or `INSERT`, so a common worker
  statement can now fail. Add `ORDER BY` or `SKIP LOCKED` to the locking query,
  or a `deadlock-safe` comment with the reason.
- [`postgres-held-client-imported-calls`](rules/postgres-held-client-imported-calls.md)
  now judges callbacks such as `Promise.all(ids.map(...))` in the function that
  holds the client, so a `pool.query` in such a callback is reported. Query on the
  checked-out client, or release it first. It follows Go, Swift, Python and C# connections through
  errors, `finally` and `defer`. In Python and C# any call is taken to be able
  to throw, so some new findings can be for errors that cannot happen.
- The same rule now follows an error that skips a release into the `catch` or
  `finally` it reaches. A common new finding in Swift is an inner `catch` that
  wraps the error:

  ```swift
  do {
      let conn = try await pool.leaseConnection()
      do {
          try await conn.query("select 1")
      } catch let error as PSQLError {
          conn.close()
          throw OrderError.failed
      }
      conn.close()
  } catch OrderError.failed {
      try await Courier.send() // reported
  }
  ```

  An error of another type gets past the inner `catch` with the connection held,
  and one file does not show whether the query can throw an `OrderError`. If it
  cannot, the finding is false. Release with `defer`, or make the external call
  after the outer `do`. In Python and C#, an outer handler for the same type as
  the inner one stays quiet, also when a query argument reads a property such as
  `order.id`. This does not hold when a statement outside the inner `try` can
  fail while the connection is held. The
  [saved examples](../test-cases/rules/postgres-held-client-imported-calls/fixture/native-swift/CatchAllHandlers.swift)
  mark each reported line. In Swift, an inner `catch let error as Error` takes
  one type where the same file declares its own `Error` in scope, such as a
  nested `enum Error: Swift.Error`. An outer `catch` around it is then
  [reported](../test-cases/rules/postgres-held-client-imported-calls/fixture/native-swift/ErrorNames.swift).
  Write `as Swift.Error` or a plain `catch` to release for every error.

- It can also report an external call that a transaction callback returns, or one
  that is awaited through `.then`. `return fetch(url)`, `() => fetch(url)`,
  `return Promise.all(urls.map(notify))` and `await fetch(url).then(parse)` used
  to be silent. The client stays checked out until that promise settles. Move the
  call outside the transaction, or release the client first.
- In Go it can report a second checkout or an external call when the pool is a
  struct field or package variable from another file of the package, a field of a
  variable with a known struct type, or behind an inner variable with the same
  name as the pool or its struct. In Go, C#, Swift and Python, a receiver of
  unknown type is now quiet when its file uses no PostgreSQL driver and no known
  connection is held, and so is a file without a driver that does not parse, and
  such a C# file with top-level statements. The
  [skill reference](../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-held-client-imported-calls.md#native-pools-go-c-swift-python)
  lists what counts as a driver. A `no-mistakes-disable` comment for one of these
  old findings is now unused: delete it. See the
  [saved example](../test-cases/rules/postgres-held-client-imported-calls/fixture/native-driver-proof).
- [`postgres-lock-reason`](rules/postgres-lock-reason.md) can report two kinds of
  lock that it missed. A reason above a statement no longer covers an arrow
  inside a larger value, such as an object property: move the reason inside the
  arrow, to the line above the lock call. A call that receives SQL written through
  `!`, `as` or parentheses, such as `options!.text = SQL.lock`, now gives an
  `unanalyzable` finding or advisory. See the
  [object](../test-cases/rules/postgres-lock-reason/fixture/statement-above/src/object-arrow.ts)
  and the
  [casts](../test-cases/rules/postgres-lock-reason/fixture/followed-helpers/src/arguments-reported.mts).
- PostgreSQL rules that report unresolved SQL, such as the
  [lock inventory](rules/postgres-lock-inventory.md) and
  [no OFFSET](rules/postgres-no-offset.md), can now report a query as
  unresolved when a helper, imported or in the same file, gives the query's
  statement to a call that cannot be followed, as in
  `log({ ...context, statement })`. That call may append SQL. It was skipped
  before, so the query passed, or a lock that the call appends was missed. The
  new finding does not depend on a lock. With a `trustedSqlTags` tag that does
  not bind every value, a query is also unresolved when it uses a fragment that
  a later spread may replace, as in ``{ filter: sql`active`, ...options }``, or
  a name from outside the helper that a spread may replace or that is in a list,
  unless the name is a `const` of a number, text or boolean in the same file. A
  known fragment that a helper gives to another helper of its module is now
  read, so its lock can be a new finding. Some findings disappear instead:
  [EXPLAIN write rollback](rules/postgres-explain-write-rollback.md)
  (`postgres-explain-write-rollback`) and
  [JSON relation ids](rules/postgres-json-relation-ids.md)
  (`postgres-json-relation-ids`) give no finding for such a query, also with
  default options, and neither does a rule with `unanalyzableSql: ignore`.
  Leave the statement out of the object, or make the call outside the helper if
  it does not change the statement. A call there that does append can still hide
  a lock. The
  [saved example](../test-cases/rules/postgres-lock-inventory/fixture/imported-fragments/src/skipped.mts)
  shows these queries beside others that are still read.
- [Held PostgreSQL clients](rules/postgres-held-client-imported-calls.md) now
  treat a parameter typed as a `pg` pool, such as `count(db: Pool)`, as a pool.
  A function that runs `await db.connect()` and then calls `db.query()` or
  `fetch()` before the release used to pass. The callback of a configured
  `transactionHelpers` entry now also counts as held when the rule does not know
  the pool argument, as in `withTransaction(getPool(), async () => fetch(url))`.
  A class field that holds a `pg` pool, such as `this.pool` or `this.#pool`,
  counts as a pool too, so a method that runs `await this.pool.connect()` and
  then queries `this.pool`, calls a helper that does, or calls `fetch()` before
  the release is reported. Query on the checked-out client, move the external
  call, or release the client first. A write to a property of the parameter, or
  of a `const` alias of a pool, such as `db.options.max = 1`, does not stop these
  reports. A `Pool` type that comes through `export * from "pg"` counts too;
  `new Pool()` imported that way is still not read. A configured helper is still
  not reported where it runs its own callback, also when the entry names its
  package or the helper reassigns its pool parameter.
- [Locks on written rows](rules/postgres-lock-written-rows-only.md) now follows
  a helper that calls the transaction directly, as in `await saveOrder(id, query)`
  with `query` from a transaction factory. `check` can newly fail in these ways:
  - A lock finding inside the helper was hidden before. Fix the lock.
  - A lock in the calling function can newly be reported too, because what the
    helper writes is now known.
  - A new `unanalyzable` appears where there was none, because the helper is now
    followed to a call where its transaction is not known. One case: the helper
    is also called inside `withTransaction`, and another caller passes a
    `beginTransaction()` result from inside a callback given to `retry()`. Open
    the transaction in the function that calls the helper, here inside that
    callback.
  - A saved baseline holds an `unanalyzable` entry for a call that is now
    followed. The entry is stale: run `check` with `--write-baseline`.
  - A disable comment for such an `unanalyzable` is now unused. Delete it. With
    `reportUnusedDisableDirectives: report`, it makes `check` exit 1.
- A copy, child or partition of a table now stays known after a migration
  statement that `check` cannot read.
  [`postgres-column-naming`](rules/postgres-column-naming.md) and other catalog
  rules then run checks that they skipped, and can report a saved catalog that
  differs from the migrations. `upsert-overwrites-all` of
  [`postgres-sql-shape-policy`](rules/postgres-sql-shape-policy.md) now reports
  `SET (a, b) = ROW(EXCLUDED.a, EXCLUDED.b)`.
- `no-mistakes check` no longer crashes on a folder with more than 20 SQL files
  that mixes names with and without a number. It now reports the findings. The
  replay order of such a folder can differ.
- An advisory for partly unread SQL in a file that is not valid UTF-8 names the
  line of the statement instead of line 1.
- Allow entries of PostgreSQL rules can now be reported as stale. The rules no
  longer report some correct SQL, so an entry that silenced such a report has
  nothing left to allow, and a check that passed can fail. Delete the entry.
  Known cases are an `allowedIndexes` entry of
  [redundant indexes](rules/postgres-redundant-index.md) for an index that a
  later `DROP INDEX public.idx` removes, and an `allow` entry of
  [object names](rules/postgres-object-naming.md) for a plural such as
  `table:menus`. In the
  [saved example](../test-cases/rules/postgres-redundant-index/configs/qualified-drop-stale-allow.yml),
  the entry for a dropped index is the finding.
- [Redundant indexes](rules/postgres-redundant-index.md) no longer treats
  `DROP TABLE Kept` as a drop of the quoted table `"Kept"`, so an index of
  `"Kept"` can now be reported. `DROP TABLE PUBLIC.removed` now does drop
  `public.removed`, which removes findings and can leave a stale
  `allowedIndexes` entry. The
  [saved example](../test-cases/rules/postgres-redundant-index/fixture/dropped-table-spelling)
  shows both.
- [`postgres-redundant-index`](rules/postgres-redundant-index.md) now compares
  table, schema and column names the way PostgreSQL reads them: a quoted name as
  written, an unquoted name in lower case. Indexes on `Folded` and `folded` now
  compare as one table, so a passing check can exit 1; the saved
  [example](../test-cases/rules/postgres-redundant-index/fixture/folded-table-names)
  shows it. Drop the index that the finding names. In the other direction the
  rule no longer reports an index on `"Kept"` as covered by one on `Kept`:
  PostgreSQL reads the unquoted name as `kept`, a different table, so that
  finding was wrong and goes away.
- [`postgres-redundant-index`](rules/postgres-redundant-index.md) now reports a
  redundant index whose covering `UNIQUE` or `PRIMARY KEY` constraint is
  created in the same file after a `DROP TABLE` of that table. The implicit
  index compared as if it were written at the start of the file, so the earlier
  drop removed it and the finding was lost; a passing check can now exit 1. A
  `DROP TABLE` after the create still removes it.
- [`postgres-bounded-statements`](rules/postgres-bounded-statements.md) now judges
  the inner query of `IN (SELECT …)` and `= ANY(ARRAY(SELECT …))` after any expression
  over the columns of one table, as it does after a plain column. Examples are
  `LOWER(col)`, `id::text` and `COALESCE(a, b)`. An inner query that can read a whole
  table is a new finding, also when a key bounds the outer query, as in
  `id = $1 AND id::text IN (SELECT note FROM hosts)`. So is a correlated inner query
  that uses no key. One that compares a key of its table with the outer row stays
  accepted. Give the inner query a `LIMIT` or a key. Three conditions on a derived
  table no longer count as a key: one on a value computed from two derived tables,
  one on a `RETURNING` column of an `INSERT … SELECT` that the source gives another
  position, and `IS NOT DISTINCT FROM` on a constant `NULL`.
- The PostgreSQL rules now read more SQL that they skipped or reported as
  `unanalyzable`, so they can report true findings in it, such as a lock without
  a `lock-reason:` comment or a `SELECT *`. They read
  [filters that a function collects](postgres-facts/finite-sql-alternatives.md#local-lists)
  in its own array and joins,
  [counted parameters](postgres-facts/finite-sql-alternatives.md#counted-parameters)
  such as `$${values.push(id)}`,
  [shared column lists](postgres-facts/closed-identifiers.md#column-lists) such
  as `NAMES.join(', ')`, and text built before an `if` that returns or throws.
  With `baselineRatchet`, the `unanalyzable` entry of a statement that is now
  read is stale, and the check exits 1 until you prune it with
  `--write-baseline`. A `no-mistakes-disable` comment for that report is unused:
  remove it, because it fails a run with `reportUnusedDisableDirectives: report`.
  The saved examples for
  [filters](../test-cases/rules/postgres-lock-reason/issue-8755/fixture) and
  [column lists](../test-cases/rules/postgres-lock-reason/issue-8756/fixture)
  also show the forms that stay unread.
- The PostgreSQL rules now read `EXECUTE format('...', a || b)` in a `DO` block. A
  joined argument used to hide the whole statement, so a rule that already judges
  `EXECUTE format('...', a)` can report one more statement.
- [EXPLAIN write rollback](rules/postgres-explain-write-rollback.md)
  (`postgres-explain-write-rollback`) and
  [JSON relation ids](rules/postgres-json-relation-ids.md)
  (`postgres-json-relation-ids`) now say when an executed query could not be
  read. These are advisories by default. A repository that sets
  `unanalyzable: report` can now fail on the EXPLAIN rule; the JSON rule stays
  advisory. Set `unanalyzable: ignore` on either rule to turn them off. The
  EXPLAIN rule stays quiet when the known start is another statement, and the
  JSON rule when the unread part cannot put JSON into a column. It takes the
  column types from the schema catalog, so set `postgresCatalog.sqlInclude`
  before you judge its advisories. Both rules judge each arm of a ternary, `||`
  or `??`, and an arm that is not read counts as unknown. Both rules now also
  check a `{ text, values }` query like the same text passed plainly, so an
  identifier or a plan in one can be a new finding. The saved EXPLAIN
  [examples](../test-cases/rules/postgres-explain-write-rollback/fixture/unread/src/use.mts)
  show both sides, and the JSON examples have a file with
  [advised](../test-cases/rules/postgres-json-relation-ids/fixture/unread-columns/src/advised.mts)
  and one with
  [quiet](../test-cases/rules/postgres-json-relation-ids/fixture/unread-columns/src/quiet.mts)
  queries.
- The EXPLAIN rule stops reporting a query or script that cannot be parsed when
  `explain` is only in a comment, a string or a name, such as the body of a
  function. A query with a `DO` block that may run an `EXPLAIN` is still
  [reported](../test-cases/rules/postgres-explain-write-rollback/fixture/words/src/blocks.mts),
  and a `.sql` script with one now is too. The rule also stops reporting a
  script that cannot be split into tokens and never mentions the word, and a
  plan without `ANALYZE` that has an unknown part or cannot be parsed.
- [Row identifiers in JSON](rules/postgres-json-relation-ids.md) are now found in
  `SET (kind, payload) = ROW(…)` and `SET (kind, payload) = (SELECT …)`, in
  `UPDATE` and in `ON CONFLICT … DO UPDATE`. Only the plain list `(…)` was read
  before. The findings are advisories, so the exit code changes only with a
  baseline ratchet. The
  [saved example](../test-cases/rules/postgres-json-relation-ids/fixture/column-lists/db/fail.sql)
  holds each form.
- Four PostgreSQL rules now report forms that they passed, so a repository that
  already configures one can get new findings:
  - [`postgres-required-predicates`](rules/postgres-required-predicates.md)
    checks a textual `require` on `UPDATE` and `DELETE` too, and `table: posts`
    matches `public.posts` and `posts` in any other schema. For an entry that
    tests a column's null or boolean state, such as `col IS NULL` or
    `col = false`, a write is a finding only when its statement never names the
    column. Put a disable comment directly above the line of the `UPDATE` or
    `DELETE` that names the table. One above the `WITH` does not cover a write
    inside or after it.
  - [`postgres-require-query-annotation`](rules/postgres-require-query-annotation.md)
    no longer exempts a batch that runs more than `BEGIN`, `COMMIT` and
    `ROLLBACK`, and an empty first comment no longer borrows a later one. A
    nested comment is now read whole, and a statement with a non-breaking space
    before the comment, or with an unterminated nested comment, no longer counts
    as annotated.
  - [`postgres-duplicate-function-body`](rules/postgres-duplicate-function-body.md)
    groups copies that differ only by the table of `INSERT INTO t (cols)` or by
    a column word such as `name`.
  - [`postgres-lock-inventory`](rules/postgres-lock-inventory.md) lists a gap
    for an unrecognized use of a transaction in the function that opens it, such
    as `new Repo(tx)`, `tx.execute(sql)`, or `work(tx.client)` where `work` is a
    callback that cannot be followed. `work(tx)` was listed already. A new gap
    fails `check` until you make the call static or, with
    `baselineUnanalyzed: true`, record it: run
    `no-mistakes postgres lock-inventory`, review the entry under
    `unanalyzedAdded`, and add a line with its `file`, `key` and `reason` to the
    baseline file. `--write-baseline` does not add entries to a baseline that
    exists.
    [`postgres-lock-reason`](rules/postgres-lock-reason.md) reports an advisory
    at the same places, and
    [`postgres-lock-written-rows-only`](rules/postgres-lock-written-rows-only.md)
    can count them as unanalyzed. The
    [saved example](../test-cases/rules/postgres-lock-inventory/fixture/opened-transaction-gaps/src/jobs.ts)
    shows the forms.
- [`postgres-catalog-counts`](rules/postgres-catalog-counts.md) no longer names
  SQL statements of a file whose count did not change, and no longer points at
  one. Counts and the format of `baselineFile` stay the same, but the message and
  the place of a finding can change, so `check` can go from exit 0 to exit 1:
  - A disable comment on a statement that only moved no longer hides the finding.
    Review the finding, then move the comment to the reported line.
  - Where the rule is advisory and uses `baselineRatchet`, the finding at its new
    place is a new entry and its old row is stale. Read what changed first, then
    run `no-mistakes check --write-baseline --allow-growth`. It accepts every
    other new entry too, and `--write-baseline` alone still exits 1.

  In a file that already had statements, the message now says that the new one can
  be at another line than those it lists. When one statement goes and another
  comes in a file, its count stays equal, and the new one is no longer named when
  the count of another file rises. The
  [saved example](../test-cases/rules/postgres-catalog-counts/moved) shows the
  messages for moved, inserted and removed statements.

### Dependencies, exports and imports

- [Forbidden dependencies](rules/forbidden-dependencies.md) can report more
  paths:
  - through a literal file read inside a module-level callback, such as a test
    body or a route handler passed to `app.get()`. The
    [saved example](../fixtures/test-plan/test-body-resources/src/api.ts) shows
    one;
  - through `import type` or `require()` of a workspace package that has no
    build output;
  - through a folder named like a glob, such as `app/[slug]`, whose relative
    globs now give edges there and no longer in `app/s` and other similar names;
  - through Go files that use each other inside one package, a local Swift
    package of an Xcode workspace, or a target built by a `Package.swift` helper.
  - to a file that a program is started with, such as
    `spawn("node", ["server/job.mjs"])`, through the new `process` edges;
  - from a workflow `run` step, to a script or preloaded file behind a flag, as
    in `node --import ./scripts/hook.mjs scripts/run.mjs` or
    `deno run --config deno.json scripts/run.ts`, and to the script of the folder
    in `pnpm -C app run build` or `yarn --cwd app build`. The value of a flag such
    as `--env-file .env` is no longer a `workflow-run` edge;
  - through a navigation in an inline handler, `try`, `switch`, a loop or a
    similar place, through the new [`route` edges](graph-edges.md). An awaited
    `fetch("/api/x")` also gives one;
  - to a page that a Playwright spec opens through a page object, a fixture or a
    helper, and what that page imports. See the
    [saved example](../fixtures/test-plan/playwright-page-objects/boundary.no-mistakes.yml);
  - through a queue producer or worker inside a loop, a class member, `switch`,
    `finally` or a callback. See the
    [saved example](../test-cases/codebase-analysis/queue-producer-forms);
  - through a Go import of a configured folder below a parent `go.mod`, of a
    vendored package, or of a folder without `go.mod`.

  Some of these findings can also go away: a removed `process` edge, or a
  parameter that hides an imported queue. A rule follows the edges above when
  `relationships` is omitted.

- [`server contracts`](cli/server-contracts.md) can list more client references
  and mismatches, and `app.get("env")` no longer counts as a route.
- [Production exports used only by tests](rules/production-exports-only-used-by-tests.md),
  `forbidden-dependencies` and other checks that follow C# files can report more
  in a .NET project with several target frameworks. With the SDK installed, such
  a project had no default compile files, so its files belonged to no project.
- [Production dependencies](rules/production-dependency-declarations.md) are now
  checked behind `.js`, `.jsx`, `.mjs` and `.cjs` names of TypeScript files and
  behind tsconfig `paths` and `baseUrl`.
- [Workspace closures](rules/forbidden-workspace-closure.md) now follow a sibling
  named by a version range that its version satisfies.
  [Workspace cycles](rules/workspace-package-cycles.md) read ranges as npm does,
  so some cycles appear and others go away: `<=1.2` matches 1.2.5, and `>1.2`
  no longer does.
- `production-exports-only-used-by-tests` now follows `export *`, namespaces and
  `import()`, and knows which export `<ns.X />` uses. It can report an unused
  export where it only gave an advisory before.
- A folder or project root such as `apps/[tenant]` is now matched by rules scoped
  to it, so they can report there.
  `config resolve` prints such a folder escaped, as `apps/[[]tenant[]]/`.
- [`package-json-nested-workspace-coverage`](rules/package-json-nested-workspace-coverage.md)
  now reads `workspaces.packages`, so it can report unused and wildcard entries
  there.
- [Forbidden dependencies](rules/forbidden-dependencies.md) in a batched
  `analyzeProject()` check can now report a read of an untracked file that Git
  does not ignore, as `check()` and the CLI already did. In the
  [saved example](../fixtures/gitignore/forbidden-dependencies-untracked-resource),
  a rule forbids `data/**` and `src/api.ts` reads the untracked
  `data/route.json`. The batch returned no finding and now returns one. A Node
  caller that fails on findings can fail after an upgrade: remove the read, or
  allow the file under `exceptions`. Files that Git ignores stay quiet.
- [Forbidden dependencies](rules/forbidden-dependencies.md) with `resource` in
  its relationships, or with no `relationships` set, can now report a TypeScript
  file behind a `.js` URL and what that file imports, also in the CLI `check`.
  `new URL("./resize.worker.js", import.meta.url)` led only to
  `resize.worker.js` when that file existed. It now leads to
  `resize.worker.ts` too, which emits it. Remove the reference, or allow the
  reported file under `exceptions`. The
  [saved example](../fixtures/test-plan/module-url-beside-source) has both files.
- [`pnpm-release-age-policy`](rules/pnpm-release-age-policy.md) now compares
  every npm Dependabot update entry that covers the repository root, including
  an entry that uses `directories` with `/` or a root-matching glob. It also
  reads `.github/dependabot.yaml` when `.github/dependabot.yml` is absent. A
  repository using one of these forms can newly fail:
  - A covering entry leaves a registered package out of `cooldown.exclude`. Add
    the package.
  - A glob in `cooldown.exclude` matches a locked package that is not in
    `permanentPackages`, as `@types/*` can, or matches no package in that list.
    Remove the glob or narrow it.
  - An item of `cooldown.exclude` or `cooldown.include` is not a string or not a
    valid package-name pattern. Correct or remove it.

  YAML merge keys are applied, so a cooldown supplied through `<<` no longer
  counts as empty. An entry with `open-pull-requests-limit: 0` is not compared,
  because it turns version updates off. Nor is one with `default-days: 0`, which
  delays nothing, unless a `semver-*-days` value above 0 still delays some
  updates. When an entry uses `cooldown.include`, a registered package that no
  item names is no longer reported.

- An import of `./panel.jsx` now also resolves to `panel.d.ts` when there is no
  `panel.tsx`, `panel.ts` or `panel.jsx`, as in TypeScript. The graph gets an
  edge to the declaration file, so
  [Forbidden dependencies](rules/forbidden-dependencies.md) can report a path
  through it, and a test plan can select more tests after a change to it.

### GitHub Actions and `run:` scripts

- Words after a redirect are now read as arguments, as Bash does. In
  `gh api "repos/x/y" 2>/dev/null -f name=foo`,
  [`gh-api-argument-safety`](rules/gh-api-argument-safety.md) now checks
  `-f name=foo`. Other rules for Actions can report more on lines with a
  redirect.
- `\"`, `\'` and `case` patterns are read as Bash reads them. The rules can
  report commands they missed, for example inside `sh -c "echo \"$X\" && ..."`.
  Some blocking findings become advisories or go away.
- [`github-actions-docker-host-ports`](rules/github-actions-docker-host-ports.md)
  now judges a `-p` written after a redirect, such as
  `docker run -d 2>&1 -p 8081:80 nginx`. With `requireWorkspaceUser` it judges a
  `-v`, `--mount` or `--user` written after one too, so it can report more: a
  workspace mount after a redirect was quiet before. An unquoted `<name>`
  placeholder is read as a redirect, as Bash reads it, so a port after one is no
  longer reported.
- [`github-actions-download-integrity`](rules/github-actions-download-integrity.md)
  now judges `curl`, `wget` and `downloadHelpers` inside `$(...)`, backticks,
  `<(...)`, `>(...)` and `-c` scripts. A common new finding is
  `VERSION=$(curl …)` on a host that is not trusted.
- `github-actions-run-command-policy`, `github-actions-workflow-script-paths`,
  `github-actions-env-policy` and `github-actions-no-insta-snapshot-updates` now
  judge commands behind an option value of `env`, `sudo` or `xargs`, such as
  `xargs -n 1`, `sudo -Eu ci` and `env -u CI`.
- `docker-build-secrets` now follows secrets through shell and `env` variables,
  `github-actions-vitest-project-selection` reads past the options of `nice`,
  `env`, `sudo` and `time` to `vitest`, and `shellcheck-runner` selects a script
  by the interpreter its shebang runs, such as `#!/usr/bin/bash`.
- [Workflow script paths](rules/github-actions-workflow-script-paths.md) can
  report a file that `node`, `tsx` or `ts-node` preloads with a flag such as
  `--import` or `--require`. Add the file to the path filter that the finding
  names. For `tsx` and `ts-node` it also judges the script after `--import` or
  `--loader`, and for `node` after `--experimental-loader`. The `unused` check of
  `github-actions-env-policy` reads preloaded files too, so a variable that only
  such a file reads is no longer reported. A preload given as a variable
  (`node --import "$HOOK" run.ts`) can newly give `unanalyzable`. For `unused`,
  such a preload, or one with an absolute path, hides the scope, so a variable
  reported as unused before may no longer be.
  The graph has more `process` edges, so a test plan can select more tests
  and give more `process-spawn` warnings. Some edges go away: those to files of
  another program in a `Bun.spawn` array, behind a wrapper with no runtime after
  it, after `python -m`, and to the value of a flag such as `--env-file x.mjs`.
  See the
  [saved example](../test-cases/rules/github-actions-workflow-script-paths/fixture/command-forms/.github/workflows/bad.yml).
- A flag that changes the folder (`uv --directory`, `env -C`, `pnpm -C` or
  `--dir`, `yarn --cwd`, `bunx --cwd`, `bun --cwd`) now moves the `process`
  edge to the file in that folder, so a check or test plan sees that file
  instead of one with the same name where the launch started. A folder that
  cannot be read, or an absolute one, gives no edge. `dependencies` and
  `dependents` report it as `unreadable-launch-folder` where it can change the
  answer. Test planning still selects the tests behind such a launch for every
  file it could name, with `unreadable-launch` in `via`, and `tests plan` and
  `impacted-checks` warn when a changed file could be that file.
- [Git identity writes](rules/no-git-identity-mutation.md) after `&&`, `||`,
  `;` or `|`, inside `$(…)` and in folded `run` steps can now be reported.
  `echo "x" && git config user.name bot` used to pass. Fix the script or disable
  the line. See the
  [saved example](../test-cases/rules/no-git-identity-mutation/fixture/cases/shell-commands/release.sh).
- [Cache key digests](rules/github-actions-cache-key-policy.md) written in
  single quotes can now be reported. The shell writes `echo 'digest=${digest}'`
  as it stands, so the key never changes with the lockfile. Use double quotes.
  See the
  [saved example](../test-cases/rules/github-actions-cache-key-policy/fixture/written-digest/.github/workflows/single-quoted-plain.yml).
- [Workflow script paths](rules/github-actions-workflow-script-paths.md) can
  now give an advisory for a script that pnpm, npm or npx runs in a workspace
  package, such as `pnpm --filter web exec node dist/cli.js`. With
  `unanalyzable: report` it fails the check. The opposite also holds: a missing
  path trigger for such a script used to fail the check, and by default it is
  now only this advisory. `unanalyzable: report` keeps it failing. The
  [saved example](../test-cases/rules/github-actions-workflow-script-paths/fixture/workspace-packages/.github/workflows/web.yml)
  also shows the commands that stay quiet.
- [Workflow environment variables](rules/github-actions-env-policy.md) with
  `unused` can now report that a variable cannot be proven unused, when its step
  runs a script in a workspace package, such as `pnpm -r exec node
  scripts/build.mjs`. The rule used to read the script of that name at the root
  of the repository instead. With `unanalyzable: report` it fails the check.
  Run the script with a literal `working-directory`, or list the variable in
  `unused.allow`. See the
  [saved example](../test-cases/rules/github-actions-env-policy/fixture/workspace-packages/.github/workflows/ci.yml).
- Three spellings of a command in a `run` script no longer hide it, so the rules
  that read these scripts can report it for the first time:
  - The command after `\;&&` with no space, as in
    `find . -exec chmod +x {} \;&& tar -xf a.tar`, for example in the
    [run command policy](rules/github-actions-run-command-policy.md). The same
    holds after an escaped `|` or `&`.
  - Commands after an escaped quote, and nested downloads, in a step with
    `shell: /usr/bin/env bash {0}`. This changes the
    [run command policy](rules/github-actions-run-command-policy.md) and
    [download integrity](rules/github-actions-download-integrity.md).
  - A command on the line of its `case` pattern, as in
    `case "$1" in a) git diff "$BASE".."$HEAD" ;; esac`. This changes
    [pull request diff ranges](rules/github-actions-pr-diff-range.md),
    [polling jobs](rules/github-actions-no-poll-wait-job.md) and
    [Vitest project selection](rules/github-actions-vitest-project-selection.md).
- [`container-image-policy`](rules/container-image-policy.md) can newly report
  more images, so `check` can go from exit 0 to exit 1:
  - The default BuildKit image, `moby/buildkit:buildx-stable-1`, of a plain
    `docker/setup-buildx-action` step. Name a pinned image from an allowed
    registry with `driver-opts: image=…@sha256:…`. Under `requireDigest: true`,
    allowing `docker.io/moby/` removes only the registry finding, and the pinned
    `image=` is still needed.
  - Images named with `image=` in `driver-opts` and in `append` nodes of that
    action.
  - A `runs.image: docker://…` in a Docker action.
  - An expression in `driver`, `driver-opts` or `append` that may name the image
    now follows `unanalyzable`. Write the value literally, or list the exact
    expression in `allowedExpressions`.

### Queues

- Queue policies now run in `no-mistakes check` as soon as their own key under
  `queues` is set: `requiredJobOptions`, `requiredJobOptionsByQueue`,
  `singleFlight`, `unboundedJobRetention` and `jobStateAsRecord`. They used to
  stay silent unless a project also declared producer or worker globs, so
  `check` can now exit 1 with an unchanged configuration. The saved examples
  show [the first three](../fixtures/check/queue-standalone-options) and
  [the last two](../fixtures/check/queue-standalone-policies). An `allowPaths`
  entry of `unboundedJobRetention` or `jobStateAsRecord` that suppresses nothing
  is now an advisory, and fails the check with
  `reportUnusedAllowEntries: report`. A queue call whose options cannot be read
  gives a "was not judged" warning.
- In `no-mistakes check`, a file that does not parse no longer hides the queue
  findings of other files, so new findings can appear beside it. The
  [saved examples](../fixtures/check/queue-unread-files) hold each case. Fix the
  file that the message names:
  - With producer or worker globs, the file is still an `incomplete` entry with
    exit 1.
  - Without globs, it is a warning, and nothing in that file is checked. It is an
    `incomplete` entry with exit 1 when it can change the answer, such as a file
    that names `bullmq`. A configured test file is only a warning, unless
    `queues.includeTests` selects it.
  - A finding that the file could disprove, such as a producer without a worker,
    is a warning.
  - JSX in `.js`, `.mjs` and `.cjs` files is read. `queues check` does not read
    such a file yet.
- [Queue checks](cli/queues-check.md) now see a BullMQ queue that a class
  holds in a field, as in `this.queue.add("send", {})`. They also read a worker
  declared as a class: `extends Worker` and a NestJS `@Processor`. A `const` or
  field that holds a default import or a namespace member of a queue module is
  followed too.
  An `unmatched-producer` for a job that such a worker class handles goes away.
  With `queues.singleFlight`, 0.117.0 panicked on a file where a processor that
  calls a single-flight function is declared before its `new Worker(...)`. That
  file is read now.
  In a file with a `new bullmq.Worker(...)` on a namespace import, or with a
  `new Worker` after a call of a namespace factory such as
  `ns.createWorker("a", processA)`, the jobs a named processor handles now belong
  to the right worker. Wrong `unmatched-*` findings on that file go away. New ones
  are right: `unmatched-producer` for a job that the processor of its own queue
  does not handle, and `unmatched-worker` for a handled job that nothing
  enqueues. Handle the job, or remove the unused handler.
  `queues check` and `check` can exit 1 where they previously exited 0, with no
  new configuration: `unmatched-producer`, `invalid-job-id`, `debounce-ttl`,
  `mixed-priority`, `queue-cycle`, `self-dedup-enqueue` and
  `shared-queue-rate-limit` can now appear. `unmatched-producer` also appears
  for a job name that a class's `process` method does not dispatch. An
  `unmatched-worker` finding can turn into
  `unmatched-worker-unresolved-producers`. Class workers, and workers whose
  queue only a class field declares, are not judged as unused. `queues edges` and
  the `queues` report lists can now contain worker classes. `tests plan` and
  `dependents` do not follow them yet.
  With their configuration, `unbounded-job-retention`, `missing-job-option` and
  `single-flight-ordering` can also fail for these queues, and
  `job-state-as-record` adds advisories. `defaultJobOptions` is checked
  wherever a queue is constructed.
  When you upgrade, add the missing worker for a reported job that really has
  none. If only a test enqueues it, declare that file in a `tests.*` scope. For
  a retention or required-option finding, set the key on the call or in the
  queue's `defaultJobOptions`.

### Paths given to `react`, `queues`, `server` and `flow`

- `./file`, an absolute path under the root, a root of `.` and the exact path of
  a dynamic page such as `app/[slug]/page.tsx` now match files. They used to
  return empty or partial results, so `react check --assert-no-fetch` can exit 1
  where it exited 0. This covers `react`, `queues`, `server`, `data-pw --scan`,
  `flow` and their Node API functions. `flow` prints the absolute root instead
  of `""`, and `import-usages` with a relative root prints root-relative files
  and an absolute `roots` entry. See the
  [saved example](../test-cases/node-api/path-spellings/fixture).

### Playwright

- [Playwright plans and reports](cli/playwright.md) keep the root `baseURL` and
  `testIdAttribute` when a project spreads `devices["Desktop Chrome"]`, or an
  object whose keys are all other settings, such as
  `...(process.env.CI ? { launchOptions: { slowMo: 50 } } : {})`. Both used to be
  lost: a spec that opens an absolute URL covered no route and was left out of
  plans, and `getByTestId` was matched by the default or the configured
  attributes. Plans can now select more tests. `playwright check` covers more
  routes. It and the [`playwright-coverage`](rules/playwright-coverage.md) rule
  can report a selector as uncovered that only the wrong attribute matched.
  [`playwright-prefer-test-id-locators`](rules/playwright-prefer-test-id-locators.md)
  can newly report text locators on the routes that are now matched: use the
  test id that the finding names.
- `tests plan` and [`playwright check`](cli/playwright-check.md#settings-that-cannot-be-read)
  now warn when a `baseURL` or `testIdAttribute` that cannot be read costs a
  match. The exit code does not change. The
  [saved example](../test-cases/codebase-analysis/playwright-unread-browser-settings/fixture)
  has a config that warns and one that does not. A plan also names the specs that
  open a page through a
  [page object, fixture or helper](../test-cases/codebase-analysis/playwright-unread-page-objects/fixture).
  A diff that removes a link to a route now also selects a spec that still opens
  that route by its absolute URL when `baseURL` cannot be read.
- The ESLint rule
  [`playwright-assert-after-navigation`](eslint-rules/playwright-assert-after-navigation.md)
  now reads a test that calls `clear()`, and one with an action whose options have a
  spread, such as `click({ ...slow })`. It skipped such a test before, so a navigation
  without an assertion there is a new finding. Assert on the destination after it.
  [`playwright-require-interaction`](eslint-rules/playwright-require-interaction.md)
  reads these tests too. The
  [saved example](../test-cases/eslint-snippets/fixture/playwright-assert-after-navigation/ordinary-forms/pointer-and-form.spec.ts)
  shows each form.

### Other rules

- [`assert-no-fetch`](rules/assert-no-fetch.md) now follows a component of the
  same file that is not exported. It also follows `createElement`,
  `const Body = Loader`, `memo(Loader)`, `forwardRef(Loader)`, and `lazy` or
  `dynamic` around an `import()` with a fixed path. A page with a `fetch` behind
  one of these passed before. Now `check` and `react check --assert-no-fetch`
  exit 1: move the `fetch` out of the component tree. When a file behind one of
  these does not parse, `react check` exits 2, and `check` lists the component in
  `incomplete` in place of its own finding: fix the file. `react analyze` lists
  these children in `children` and in `inheritedFromChildren`. A child that is
  not exported has no entry of its own.
- [`csp-allowed-origins`](rules/csp-allowed-origins.md) can now fail a `check`
  that passed. The
  [saved examples](../test-cases/rules/csp-allowed-origins/fixture/report-only)
  hold each case:
  - A file in `cspFiles` with only `Content-Security-Policy-Report-Only`
    policies is an incomplete input, because browsers enforce none of them. The
    rule then judges no file, also when `cspFiles` lists others. If the file
    sets the enforced policy from a variable, write that policy there as text.
    Otherwise remove the file from `cspFiles`.
  - In JS/TS, a policy in a constant, function or variable is followed to the
    headers that read it. One that only report-only headers read no longer counts
    as enforced, so origins are judged by the other policies alone. If it is also
    exported or passed on, or if the name of its header cannot be read, the policy
    is unanalyzable and the rule judges no origin. Set the header in the file that
    holds the policy, with a name that is a string or a constant of that file, or
    set `unanalyzable: advise`.
  - Outside JS/TS, a policy is now read from its first directive to its last. The
    first directives used to be skipped, so an origin that they forbid passed, in
    a quoted policy of several lines, in single quotes, after `<name>=`, and in a
    string with escaped quotes. The rule page says
    [where a policy starts and ends](rules/csp-allowed-origins.md) in each
    format, and the
    [saved files](../test-cases/rules/csp-allowed-origins/fixture/header-forms/edge)
    show them.
  - In a chain such as `res.set(name, policy).set(name, policy)`, every call is
    now read, not only the last. See the
    [saved example](../test-cases/rules/csp-allowed-origins/fixture/header-forms/src/chain.ts).
  - A JSON, TOML or Terraform file whose only policy is a map with directive
    names as keys, such as `"img-src": ["https://cdn.example.com"]`, is an
    incomplete input. Each key used to count as a policy without any source.
    Write the policy as one string.
  - `rel="apple-touch-icon"` and `rel="mask-icon"` links are judged by
    `img-src`, as browsers do, and no longer by `default-src`. Add the origin to
    `img-src`.
- [`require-storybook-stories`](rules/require-storybook-stories.md) now follows
  a component through a tsconfig alias, a workspace package or a barrel file,
  also from `import()` where the code shows which name it takes. Findings go
  away. A story file that another story loads with `import()`, and uses, is now
  followed, so a finding in it can appear, also in a `.stories.` or `.story.`
  file outside the `stories` globs. See the
  [saved example](../test-cases/rules/require-storybook-stories/fixture/story-import-forms).
- Test globs with a leading `./` now match. A rule limited to a runner project
  whose `include` starts with `./` judged no files, and can now report. In the
  [saved example](../fixtures/test-plan/dot-slash-globs/rule/.no-mistakes.yml),
  `check` now exits 1 for an unmocked dynamic import. The same applies to
  [the other test globs](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/tests.md):
  an `exclude` with `./` now excludes, and test plans and impact queries can
  select more or fewer files. This includes `include` and `exclude` globs read
  from runner config files, so a repository with no `./` in its no-mistakes
  configuration can see different plans and `check` results. For example, the
  [saved Vitest config](../fixtures/test-plan/dot-slash-globs/runner-config/vitest.config.ts)
  with `include: ["./src/**/*.check.ts"]` selected no test before, and now
  selects the changed one. Playwright `selectorInclude` and `selectorExclude`
  ignore `./` too, and so do the `paths` and `exclude` globs of `changes`
  categories. A `selectorExclude` with `./` now excludes, so a plan can select
  fewer tests. A Playwright config's `testIgnore` is read as Playwright reads
  it, so one that starts with `./` still ignores nothing.
- [`rust-max-lines-per-file`](rules/rust-max-lines-per-file.md) no longer takes
  a lifetime for the start of a character. Counts mostly go down. A file can
  newly pass its limit when a lifetime hid a multi-line string.
- A source file with a byte that is not valid UTF-8 is no longer dropped from
  Dart HTTP edges, Kafka queue edges or Remix route discovery. Markdown, C# and
  MSBuild files with such a byte keep their edges too. Graph rules can report
  more. [`coverage-patch`](rules/coverage-patch.md) no longer reports
  the comment lines of such a file.
- [`coverage-patch`](rules/coverage-patch.md) reports a `baselineFile` row whose
  file was deleted as `unused-allow-entry`. This row, and an inline `exceptions`
  entry for a deleted file, is now also reported when the diff adds no line, as in
  a pull request that only deletes files. Delete the row, or correct its path. It
  fails with `reportUnusedAllowEntries: report`, and with `baselineRatchet` until
  the advisory is in its baseline. The rule reads `baselineFile` in such a run too,
  so a missing or malformed one fails the check there as well. An inline exception
  for a file that a sparse checkout leaves out is no longer reported. The
  [saved example](../test-cases/rules/coverage-patch/fixture/deleted-rows/base) has
  a row of each kind.
- ESLint rules that you turn on yourself can report more:
  `playwright-require-exported-component-attribute`,
  `pagination-no-exact-limit-has-next`, `no-eager-promise-fanout`,
  `playwright-assert-after-navigation` and `playwright-require-interaction`.
- [`test-no-retries`](rules/test-no-retries.md) now reads a Vitest `retry`
  written through `each`, `for`, `skipIf`, `runIf`, `extend`, `suite` or a local
  constant, in `mergeConfig` layers, and in every object a configuration
  callback returns, also from `export default function`. It and
  [`playwright-no-serial`](rules/playwright-no-serial.md) read every
  `defineConfig` argument, so a setting in a later one is reported and a later
  reset is quiet. Both also read a conditional between two configs, in Vitest
  and Playwright, and judge each branch: a retry or a serial setting in one
  branch is reported even when the other branch clears it. Conditions with the
  same text count as one condition. Saved examples show
  the [layers](../test-cases/rules/test-no-retries/fixture/layers) and the
  [choices](../test-cases/rules/test-no-retries/fixture/choices).
- [`test-no-live-repository-scan`](rules/test-no-live-repository-scan.md) can
  report more:
  - Rust: `glob`, `glob_with`, `read_dir`, `fs` and `WalkDir` under a name that
    `use` imports or renames. Add the new findings to a `baselineFile` to keep
    them.
  - C#: `Directory`, `DirectoryInfo` and `Path` without `using System.IO;`.
  - Swift: a file that imports `XCTest` without `Foundation`.

  It is quiet where the name is your own: a Rust function that the file declares,
  or a C# type, alias, or value in scope with that name. A `baselineFile` row for
  such a Rust call is now a "stale baseline entry" finding, which fails the
  check: remove the row. The
  [saved C# and Swift examples](../test-cases/rules/test-no-live-repository-scan/native/names)
  show both.

- Seven file-selection rules now report a spelling they skipped, so a repository
  that already configures one can go from exit 0 to exit 1:
  - [`package-json-workspace-coverage`](rules/package-json-workspace-coverage.md)
    without `packageRoots` reports workspace entries that match no package and
    `packages` conflicts, and lists an unreadable workspace configuration as
    incomplete. Remove or correct the entry, or fix the file.
  - [`pnpm-overrides-ban`](rules/pnpm-overrides-ban.md) reports `resolutions`
    in a root `package.json`, which pnpm 10 applies as overrides. A workspace
    member's `resolutions` is not reported. Remove the field, and upgrade the
    parent dependency instead.
  - [`pnpm-release-age-policy`](rules/pnpm-release-age-policy.md) checks the
    policy when `scopedPrefixes` is the only option. Every active package under
    a prefix is then reported as missing from `permanentPackages`, with or
    without an exclusion list, not counting `workspace:`, `link:` and `file:`
    dependencies, named directly or through a catalog. Listed release-age
    exclusions are reported as unregistered, and so is an exclusion glob such
    as `@acme/*`. Add the package or the pattern to `permanentPackages`.
  - [`file-extension-policy`](rules/file-extension-policy.md) matches an entry
    with more than one dot, such as `.test.js`. Rename the file, or add its path
    to `allowlist`.
  - [`banned-renamed-files`](rules/banned-renamed-files.md) matches an entry with
    no `extensions`, its own or rule-wide, with any single extension or none.
    Rename the file, or set `extensions` to the ones you mean.
  - [`no-empty-or-comments-only-files`](rules/no-empty-or-comments-only-files.md)
    reports a file that holds only a byte order mark, or one before its comments,
    and a file of comments where one opens on the line that closes another, as in
    `*/ /*`. It also reports comment-only Python, shell, YAML, HTML and SCSS files
    whose extensions you list in `extensions`. Delete the file, give it content,
    or add it to `intentionallyEmpty`.
  - [`terraform-iam-no-undocumented-wildcards`](rules/terraform-iam-no-undocumented-wildcards.md)
    analyzes `.tofu` files. Name the exact resources, or suppress the finding with
    a reason. A `.tofu.json` file is not analyzed: like `.tf.json`, it gets the
    `unanalyzable` finding, which `options.unanalyzable` can turn off.
- [`tsconfig-alias-folder-mapping`](rules/tsconfig-alias-folder-mapping.md) now
  reports a package in `extends` that is not installed or cannot be loaded, when
  no config that was read defines `paths`. A package without `paths`, such as
  `@tsconfig/node20`, is reported too while it is not installed. Install the
  dependencies before the check. If another config holds the `paths`, set the
  rule's `tsconfig` option to it. Otherwise `options.unanalyzable` decides:
  `advise` makes it an advisory and `ignore` omits it. The
  [saved example](../test-cases/rules/tsconfig-alias-folder-mapping/fixture/package-missing)
  shows a missing package.

- [`test-correspondence`](rules/test-correspondence.md) now reads the Kotlin
  folders `src/jvmMain/kotlin` and `src/jvmTest/kotlin`. A test under
  `src/jvmTest/kotlin` beside its helper, such as `FakeClockTest.kt` with
  `FakeClock.kt`, used to pass. The helper is now looked up in the mirrored
  source folder, so the test can be reported. Move the helper to the same package
  under `src/jvmMain/kotlin` or `src/commonMain/kotlin`, or allow the pair with a
  `test-location` row for the test in the rule's `baselineFile`.
- Wrong findings of `test-correspondence`,
  [`csp-allowed-origins`](rules/csp-allowed-origins.md),
  [`lint-rule-enforcement`](rules/lint-rule-enforcement.md) and
  [`vitest-project-mapping`](rules/vitest-project-mapping.md) go away. Allow
  entries, baseline rows and disable comments for them can be reported as stale:
  delete them.
- [`test-no-skips`](rules/test-no-skips.md) and
  [`test-no-duplicate-bodies`](rules/test-no-duplicate-bodies.md) now find Swift
  tests in a class that inherits `XCTestCase` through another class or a type
  alias, and in an `extension` of a test class. They used to read only
  `class X: XCTestCase`, so `check` can go from exit 0 to exit 1. When the base
  class is not in the files that the rule selects, an advisory names the class
  and its base. Add the file to `include`, or disable the line with a reason if
  the base is in another package. With `unanalyzable: report`, also at the top
  level, that advisory is a finding and fails the check; `ignore` drops it. The
  saved examples show both sides for
  [skips](../test-cases/rules/test-no-skips/xctest-bases/Tests) and
  [repeated bodies](../test-cases/rules/test-no-duplicate-bodies/xctest-bases/Tests).
- Rules that read Swift no longer refuse a valid file that uses `()` as a
  value, such as `completion(.success(()))`, `promise.succeed(())` or
  `return ()`. They used to call it a syntax error and check nothing in it, so
  its real findings, for example from [`complexity`](rules/complexity.md),
  [`test-no-skips`](rules/test-no-skips.md) or
  [held PostgreSQL clients](rules/postgres-held-client-imported-calls.md), can
  now appear. Disable directives in these files are found by the Swift grammar,
  so one after a string such as `#"C:\"#` works. A `swift` test plan for such a
  test file now selects its test classes instead of the whole target. The
  [saved example](../test-cases/rules/swift-unit-value/unit/Sources/Demo/Saver.swift)
  shows the forms.
- When a rule still cannot parse a Swift file, most messages now say
  `no-mistakes could not parse this Swift file` instead of naming a syntax
  error, because the file may be valid. Update a baseline or script that matches
  the old text. See
  [what to do with such a file](../plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md#swift-files-that-cannot-be-parsed).
- [DynamoDB loops](rules/dynamodb-access-safety.md) in TypeScript and Rust that
  write their own limit are now reported as loops without one. In
  `for (let n = 0; n < total; n++)` with `total += 1` in the body, the limit
  moves with the counter. A limit that is declared in the loop is reported too,
  such as `const total = page.Count` before `if (++pages >= total) break;`.
  Declare it before the loop. A write in a callback or by a pattern counts as
  well: `page.Items.forEach(() => total++)`, `[total] = next` and
  `let (total, _) = split(&page)` move the limit, and a callback that sets the
  counter back to 0 removes it.
- [DynamoDB reads](rules/dynamodb-access-safety.md) in Rust now follow a response
  whose `let` has a type, in a loop or outside one. Any `Query` or `Scan` that is
  written as `let page: QueryOutput = ...` can now be reported for a dropped
  `LastEvaluatedKey` or for a page loop without a limit. Without the type, the
  same code was already reported.
- The ESLint rule
  [`postgres-no-unbounded-query-fanout`](eslint-rules/postgres-no-unbounded-query-fanout.md)
  reports two more forms of a mapped batch: one that is spread into the array of
  `Promise.all`, as in `Promise.all([first, ...ids.map((id) => query(sql, [id]))])`,
  and one that is stored in a `const` before `Promise.all(tasks)`. Pass the queries
  through a limiter, or await them in order.

## Test plans and dependency queries

Expect some plans to be larger and some lists to be longer. No configuration
change is needed unless an entry says so.

- **A bumped package** now selects the tests that import it by a subpath, such as
  `zod/v4` or `next/link`. A package imported only by subpath is no longer
  `package-dependency-untraceable`, and with `--global-config-fallback true` it
  runs the tests behind its importers instead of the full suite.
- **A key change in a JSON catalog** listed in `testPlan.jsonAssets` that a test
  body also reads now runs every test that uses the catalog, with a
  `json-asset-key-fallback` warning. See the
  [saved example](../fixtures/test-plan/json-asset-body-reads/src/entries.test.ts).
  A test plan can also report `dynamic-resource-*` or
  `unsupported-resource-pattern` warnings for a read in a test body.
- **Workspace packages and file names:** an `import type` or `require()` of a
  package that has no build output, and an import of `./view.jsx` for
  `view.tsx`, now reach their source. A relative glob in a folder such as
  `app/[slug]` gives edges there.
- **[`dependents FILE#SYMBOL`](cli/dependents.md)** also lists files that reach
  the export through `export *`, `import * as`, `import()` or `require()`. A file
  whose use cannot be told counts for every symbol. `symbols --mode
  signature-impact`, `tests plan` and `tests impact` with a symbol use the same
  reads. `dependents --symbols` and `dependencies --symbols` can list more
  symbols. A file that reads one member of an exported namespace is linked to that
  member only, no longer to every export of the module.
- **`ignoreChangedTests`** now holds for every other framework that
  `tests plan <framework>` names, and no longer crashes for Python, Go, .NET,
  Rails, PHP, Java, Kotlin, Elixir or Dart. A Jest, Bun, Node or language plan
  that ignores Vitest goes by the Vitest config, so a test file that no Vitest
  project includes is no longer ignored.
- **Jest:** `projects` entries are read as Jest reads them. Plans gain tests that
  they left out, and lose tests of a listed config's own `projects`. A lone `'.'`
  can give an empty plan without a warning. A listed config with its own
  `projects` sets `fallback_triggered: true`, also without strict mode.
- **Cargo:** a plan selects the tests of every package that compiles a changed
  file. A file that several packages compile used to count for one of them, or for
  none when it is in no package's folder. A package with a Rust file that cannot
  be read is selected too, and `fallback_reason` names the file. A file that only
  unit tests reach, or that a binary uses with no traced integration test, widens
  to its package, and `fallback_reason` says why.
  A change behind a `pub use` selects the tests of the re-exported name. With
  only some packages in `tests.rust.packages`, an unclear file of an unlisted
  package counts for the listed packages that depend on it, not for the whole
  suite; with no such package it can select nothing. A `paths` override in
  `.cargo/config` counts as a dependency override, so it can widen a plan. A
  conditional module is followed to every file behind it: same-name `mod`
  declarations with different `#[path]` files, and `#[cfg_attr(…, path = "…")]`.
  A test-only module without a test no longer narrows a plan to a filter that
  runs nothing: the package's tests run instead. An `include!` in a
  `#[cfg(test)]` method no longer widens a plan. An attribute such as
  `#[rustfmt::skip]` or `#[cfg_attr(unix, allow(dead_code))]` does not count as
  a test. A change to a file that replaces a module in unit tests runs the
  package's tests also when an integration test mounts that file. A module that
  an `include!`d file declares again keeps the tests that use it. So does an
  import that shares its name with a module under another `cfg`. A change to one
  of two files of a module keeps its tests also when both reach the used item
  through the same glob re-export.
- **.NET:** a class with its own test attribute, such as `[SkippableFact]`, is no
  longer left out. A project with `.feature` files runs whole when its Reqnroll
  or SpecFlow steps are affected, and `.feature` files count as test files, so
  `dependents` can list them.
- **Go:** `dependents` of a Go file now lists every `_test.go` file of its
  package, and files that use a name from a grouped declaration such as
  `var Min, Max`.
- **Swift:** a change in a local package of an Xcode workspace selects the tests
  of the apps that use it. Targets built by a helper in `Package.swift` are read.
  What cannot be read gives a `swift-manifest-incomplete` or
  `swift-xcode-incomplete` warning. In the Node API, `SwiftWarning` has the new
  type and an optional `line`.
- **Swift computed names:** the first literal of a computed dependency name or
  local package path in `Package.swift` is no longer used.
  `.target(name: "Core" + suffix)` used to select the tests for `Core`, which can
  be another target; such a test now drops out of the plan. A product with a
  computed name keeps its literal `package:`. The line gives a
  `swift-manifest-incomplete` warning. A `path:` built from top-level `let`
  string constants is now read, so a plan can also gain tests. See the
  [saved example](../test-cases/codebase-analysis/swift-manifest-computed-names/fixture/Computed/Package.swift).
- **Routes:** plans can select more tests through the new `route` edges. A
  function or block that declares its own name for a route helper of the file no
  longer links to the pages of that helper.
- **Playwright:** plans follow `goto` calls through page objects, fixtures and
  helpers, and have a new warning, `playwright-navigation-unresolved`, for a
  call whose URL static code does not define. Pass that call a
  [URL that static code defines](../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-plan.md#backend-changes-in-playwright-plans),
  or run the specs that the warning names.
- [Go test plans](cli/tests-plan.md) can now select more tests, and in some cases
  fewer:
  - **More.** When a program (`package main`) uses the changed file, the tests of
    the file's own package and of the program no longer count as proof that every
    test was found, because an end-to-end test can start the program without
    importing it. Without another test the plan runs the whole module, and the
    module of the program, with a `fallback_reason`. A package that only its own
    tests covered used to run just those.
  - **Fewer.** A test is now linked to every file of its package, also when it
    uses only unexported names. When such tests were the only ones to reach a
    changed file, the plan used to run the whole module. It now runs just those
    tests, unless a program needs more as above. For example, `cmd/server`
    imports `internal/service`, which imports `internal/store`, and only `service`
    has a test. A change to `store` now runs that test, and no longer the
    end-to-end test that starts the program. Run end-to-end tests that every
    change needs in a job of their own.
- [Resource impact](../plugins/no-mistakes/skills/no-mistakes/references/docs/graph-edges.md)
  now includes untracked files that Git does not ignore, exactly as import
  resolution already does. Adding a case file to a folder a test reads and
  planning with it as a changed file selects the test before the file is
  staged; previously the plan selected nothing and printed no warning. Ignored
  files stay out of resource edges. A `.js` file in a literal
  `new URL("./file.js", import.meta.url)` no longer hides the TypeScript source
  that emits it: a change to either one selects the tests.
  `dependencies`, `dependents` and `tests impact` show the same files on
  `resource` edges.

## Comments that are now read

- [`postgres-lock-reason`](rules/postgres-lock-reason.md) reads a reason above
  the statement that appends a constant with the lock, such as
  `statement.append(LOCK)`. The
  [usage page](../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-lock-reason.md)
  lists the appends that it cannot trace.
- [`postgres-lock-ordering`](rules/postgres-lock-ordering.md) and
  [`postgres-conflict-ordering`](rules/postgres-conflict-ordering.md) read a
  `deadlock-safe` marker above the TypeScript statement that writes the SQL,
  such as the `return` of a builder or the declaration of a concise arrow
  builder. Before, only a marker at the executor call counted. The
  [saved example](../test-cases/rules/postgres-lock-ordering/fixture/directive-builders-ts/src/waived.ts)
  shows the accepted places.

## SQL relations

- [`sql-relations`](cli/sql-relations.md), `sqlRelations()` and its
  `analyzeProject()` report now return the relations of a statement that is
  split by `.append()`, also when an appended value cannot be read. Before, a
  template such as ``sql`SELECT 1 FROM items WHERE id = ${id} AND ` `` gave only
  `unparsed-template`. That row and `unread-append` stay, because the unread
  part may name more relations. The
  [usage page](../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/sql-relations.md#append)
  has an example.
  - A `return` or other expression whose appended parts are all read is now read
    as one statement, so its pieces no longer report `unparsed-template`.
  - An imported table name or helper after `FROM` reports `dynamic-relation`.
    Before, an internal marker could be returned as a relation or qualifier, or
    as part of one.

## New options

- [`postgres-relational-storage`](rules/postgres-relational-storage.md#generated-members)
  has `checkGeneratedCompositePrimaryKeys`, which is off by default. With it, a
  composite primary key member needs a foreign key also when its default
  generates a UUID. It needs `checkCompositePrimaryKeys: true`.
  A row's own generated id, such as `id` in `(id, created_at)`, is reported too,
  so list it in `compositePrimaryKeys` with a reason.

## Migration notes

- [`rust-max-lines-per-file`](rules/rust-max-lines-per-file.md) now counts one
  line less for a Rust file that starts with a `#!` shebang line or a UTF-8 byte
  order mark before a comment, a `#!` line, or a blank first line (`#![...]`
  inner attributes still count). A file that was one line over its limit no
  longer triggers a finding. Where the rule uses `baselineRatchet`, the row for
  such a finding becomes stale and `check` exits 1 until `--write-baseline`
  prunes it; a `no-mistakes-disable-file` comment for such a file becomes unused
  and makes `check` exit 1 under `reportUnusedDisableDirectives: report`. The
  [saved example](../test-cases/rules/rust-max-lines-per-file/fixture/line-counts/shebang_and_bom.rs)
  shows a file with both a byte order mark and a `#!` line.
- [`postgres-bounded-statements`](rules/postgres-bounded-statements.md) no longer
  reports a lookup by a list of lower-case keys that a unique index covers, such as
  `LOWER(handle) = ANY($1)` or `id = ANY($1) OR LOWER(handle) = $2`. A unique column
  with `CHECK (name = lower(name))` counts for `LOWER(name)` too. Neither does it
  report an inner query with a key that the outer row fixes, such as
  `h.id IN (m.id, m.parent)` or `h.name = LOWER(m.city)`, a row comparison with a
  key, such as `(id, note) = ($1, $2)`, or a key that a derived table shows as
  `h.id` or through `SELECT *`, also as `LOWER(q.name)`.
  [`postgres-materialized-view-shape`](rules/postgres-materialized-view-shape.md)
  accepts a lookup joined through such a `LOWER(name)`. With an existing
  baseline, a suppressed finding of this kind becomes stale and `check` exits 1; run
  `no-mistakes check --write-baseline` and commit the result. Delete a disable
  comment that the audit flags.
- `dead-exports` now counts `import()` and whole-module `require()`, so it can
  exit 0 where it exited 1, and `exports-of` lists more importers.
- `dead-exports`, `exports-of`, `importers` and `call-sites` now report
  `partial: true`, with the reason `computed-import`, when an `import()` or
  `require()` with a path built at run time may load the queried file, or when an
  `import.meta.glob` that cannot be read may match it. Exit codes do not change.
  Check the listed files before you delete an export.
- `import.meta.glob` now counts as a load of each file that it matches: of every
  export, or of one with `{ import: "name" }`. `dead-exports` can exit 0 where it
  exited 1, `exports-of` lists more importers, and `dependents file#symbol` and
  symbol test plans can list more files and tests. They can also leave out a file
  whose glob takes only another name from a barrel, such as
  `{ import: "routes" }`, as they already do for an `import` of another name.
- `dead-exports`, `exports-of`, `importers` and `call-sites` have a new reason for
  `partial: true`, `unresolved-glob`: a glob that may match the queried file uses
  an alias that no tsconfig `paths` entry names. Exit codes do not change. Add the
  alias to `paths`.
- [`production-dependency-declarations`](rules/production-dependency-declarations.md)
  now applies `include` and `exclude`, which it ignored before. Some findings go
  away, and a `check` can exit 0 where it exited 1:
  - findings in files that the entry's `include` or `exclude` leaves out;
  - findings in files that the `include` or `exclude` of the entry's project
    leaves out, also when the entry has no filter of its own;
  - findings in files outside the entry's `projects`. They were reported when
    another entry of this rule selected those files.

  To keep such a finding, change the filter or add the project. A file that is
  left out is still followed, so the files that it imports are still checked. A
  disable comment for this rule in such a file is no longer needed. When another
  rule covers the file, `check` reports the comment as
  `invalid-disable-directive`. With `reportUnusedDisableDirectives: report`, a
  `check` that passed then exits 1. Delete the comment. The
  [saved example](../test-cases/rules/production-dependency-declarations/filtered-suppression)
  has one.

- [`package-json-nested-workspace-coverage`](rules/package-json-nested-workspace-coverage.md)
  now applies `include` and `exclude`, which it ignored before. Findings go away
  for a root `package.json` that the filters of the entry or of its project leave
  out, or that is outside the entry's `projects`, and a `check` can exit 0 where
  it exited 1. To keep such a finding, change the filter or add the project. A
  manifest that is left out is still read, so the other roots keep their
  findings. One that cannot be read or parsed is reported below every reported
  root, also when `include` names only the root. `exclude` and `projects` still
  leave it out, and an unreadable manifest of a root that is not reported is no
  longer reported. The
  [saved example](../test-cases/rules/package-json-nested-workspace-coverage/filters)
  has one root for each side.
- [Held PostgreSQL clients](rules/postgres-held-client-imported-calls.md) in
  Python, C# and Swift: a handler no longer reports a connection that was
  checked out before its `try` or `do` when every error of the body left it
  released. The usual form is an inner handler for the same error type, or an
  inner `finally`, that releases. A `try` inside a handler or `finally` body
  still starts with the connection held. With an existing baseline, a
  suppressed finding of this kind becomes stale and `check` exits 1; run
  `no-mistakes check --write-baseline` and commit the result. The
  [saved example](../test-cases/rules/postgres-held-client-imported-calls/fixture/outer-handler-same-type)
  holds the quiet form and the forms that stay reported.
- [`require-storybook-stories`](rules/require-storybook-stories.md) now counts
  more `import()` forms in a story, so some findings go away. Where the rule is
  advisory and uses `baselineRatchet`, `check` exits 1 until `--write-baseline`
  prunes the stale rows. A disable comment that hid such a finding is no longer
  needed.
- **Findings that are gone.** Several rules no longer report some correct code.
  With a saved baseline, `no-mistakes check` can exit 1 on an entry that is now
  stale: review it and run `no-mistakes check --write-baseline`. Delete a disable
  comment or an allow entry that the run reports as unused. This includes:
  - [`postgres-column-check-constraints`](rules/postgres-column-check-constraints.md)
    for `BETWEEN`,
    [`postgres-object-naming`](rules/postgres-object-naming.md) for plural names
    that end in `us` or `is`,
    [`postgres-column-naming`](rules/postgres-column-naming.md) for quoted tables,
    [`postgres-redundant-index`](rules/postgres-redundant-index.md) for
    schema-qualified drops, and
    [`postgres-key-column-types`](rules/postgres-key-column-types.md) for keys
    copied to partitions. Move an entry for a copied key to the parent table. A
    singular name such as `order_bonus` is reported only when
    `plural.nonPluralTokens` or `plural.irregularPlurals` lists its last word.
  - [`package-json-registry-only`](rules/package-json-registry-only.md) for a
    registry `tarball` in a pnpm lockfile,
    [`swift-no-raw-print`](rules/swift-no-raw-print.md) for `func print(...)`,
    [`terraform-iam-no-undocumented-wildcards`](rules/terraform-iam-no-undocumented-wildcards.md)
    for an indexed policy document, production dependencies for an alias to a
    file of the same package, and `dead-exports` for exports that a workspace
    package with no build output keeps live.
- [`doc-consistency`](rules/doc-consistency.md) no longer checks the config file
  that declares a `bannedSubstrings` list against that list, which always holds
  the banned text. Remove a disable comment for that finding, and refresh a saved
  baseline with `no-mistakes check --write-baseline`.
- [`dynamodb-access-safety`](rules/dynamodb-access-safety.md) counts a batch
  retry loop with any counter name as bounded. Its finding changes to the one for
  a retry without backoff, or goes away when the loop waits. An immediate retry
  is an advisory by default and a finding under `warnings: report`.
- The same rule no longer makes these reports. A disable comment for one is now
  unused: delete it.
  - A full batch retry, for a batch loop that rebuilds its request in a callback
    or closure, or a Rust one whose copy of the unprocessed items is a `let`
    with a type.
  - A page loop without a limit, or a read in a loop, for a counted loop with a
    callback parameter named like the counter.
  - A read in a loop, for a Rust page loop whose response is a `let` with a type.
- [`postgres-lock-reason`](rules/postgres-lock-reason.md) now finds a
  `lock-reason:` comment above a statement that is wrapped over several lines. A
  comment above two sibling arrow functions in one array counts for neither: put
  a comment on each one.
- [`test-correspondence`](rules/test-correspondence.md) for Go sees more uses, so
  some findings end. Remove the `baselineFile` rows that `unused-allow-entry`
  then names.
- [`github-actions-run-command-policy`](rules/github-actions-run-command-policy.md)
  now applies a `requireWrapper.except` entry to a script in a variable folder,
  such as `"$GITHUB_ACTION_PATH/local.sh"`. Delete a disable comment that covered
  one if the audit flags it. The default advice names `except` only where an entry
  can excuse the command. A shell or launcher in a variable folder now has its
  inner commands judged: `"$DIR/env" curl` was one finding on the path and is now
  a finding on `curl`, whether or not `except` lists `env`. A saved baseline or a
  disable comment for the old finding can need an update.
- The ESLint rule
  [`postgres-no-unbounded-query-fanout`](eslint-rules/postgres-no-unbounded-query-fanout.md#limiters)
  no longer reports a query inside a function that is handed to a call that can be
  a limiter, such as `limit(() => query(sql))`. It cannot tell a limiter of another
  file from a wrapper without one, so findings inside an imported `retry(fn)` or
  `withTx(fn)` go away too, and so do those inside most methods, such as
  `this.timed(fn)`. Add transaction wrappers to `transactionCallbackNames` to keep
  their findings.
- [`unique-exports`](rules/unique-exports.md) no longer reports `middleware`, `proxy`,
  `instrumentation` and `instrumentation-client` of two Next.js apps for the names that
  Next.js reads from them, such as `middleware` and `config`. A second definition in
  another file, such as `lib/config.ts`, is no longer reported against such a file. A
  type and a value, or merged interfaces, that share a name in one file are no
  duplicates. Another file with that name gets one finding instead of two; for a type
  and a value, this and the exemption need `uniqueAcrossTypesAndValues: true`. The
  saved examples show
  [Next.js apps](../test-cases/codebase-analysis/unique-exports-nextjs-root-modules/fixture)
  and [one file](../test-cases/codebase-analysis/unique-exports-same-file/fixture).
- [`playwright-test-flow`](rules/playwright-test-flow.md) and
  [`playwright-require-interaction`](eslint-rules/playwright-require-interaction.md)
  count an awaited `hover()`, `clear()` and `setChecked()` as a user action, unless it
  has `trial: true`. A test that only hovers is no longer reported.
- Remove a disable comment for `unique-exports` or `playwright-test-flow` if the audit
  flags it. With `reportUnusedDisableDirectives: report`, such a comment makes a `check`
  that passed exit 1. With `baselineRatchet`, a baseline row for a finding of these two
  rules that went away is stale and does the same, until `check --write-baseline`
  prunes it.
- The `unique-exports` audit no longer flags a comment that is still needed: the second
  of two commented files that publish one definition under another name, or a commented
  definition whose re-export has a comment too. See the
  [saved example](../test-cases/codebase-analysis/unique-exports-same-file/fixture/comments-needed-default).
- [Held PostgreSQL clients](rules/postgres-held-client-imported-calls.md) no longer
  call an `allowModules` entry stale when it silences a call in a Go, C#, Swift,
  Python or Rust file, or when such a file could not be read. See the
  [saved example](../test-cases/rules/postgres-held-client-imported-calls/fixture/native-allow-usage).
- A Node API call with a time limit no longer waits until that limit and reports a
  timeout when it starts `git` or another program in a process that has run child
  processes of its own.
