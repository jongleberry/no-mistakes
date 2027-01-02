# Limits and fallbacks

These patterns need extra care when using the module-graph tools. When you hit an unsupported shape, fall back to file-search.

## Built-in skip directories

Tracked TS/JS files in `fixtures` join a dependency query whenever an analyzed
TS/JS file imports them. Tracked files in build-output folders (`build`,
`coverage`, `dist`, `target`) are followed only when
`filesystem.followBuildOutput: true` is set (default `false`); while off,
queries that report gaps emit `build-output-imports-skipped`. Check
`partial` before relying on an unused export report for an output file.
Enable the setting to let `tests plan` and `tests targets` include JS/TS tests
in those folders under the runner's own rules.
`tests plan`, `tests impact`, `impacted-checks` and the `testImpact` field of
`importers --tests` follow these chains. `tests plan` warns about omitted
build-output imports. `tests impact` omits them silently. The CLI commands
`effects` and `rsc-callers` do not follow these imports, so check these
folders for missing callers.
Explicit `filesystem.skipDirectories` exclusions win even with build output
enabled. Other languages and imported non-TS/JS assets leave these folders out.
An `import.meta.glob` alone adds no file from them. See
[imported files in built-in skip directories](docs/configuration/discovery.md#imported-files-in-built-in-skip-directories).

## baseUrl-only imports

`compilerOptions.baseUrl` resolves bare specifiers that are not listed in
`paths`. The resolver follows that setting, including extension and index-file
candidates. Prefer `paths` for explicit aliases, especially when an alias is
shared across workspace packages.

```jsonc
{
  "compilerOptions": {
    "baseUrl": "./src",
    // import 'utils' resolves to './src/utils.ts' via baseUrl
  },
}
```

## Source encodings

A source that is not UTF-8 is read the way its compiler or renderer reads it:

| Source | A byte that is not UTF-8 |
| --- | --- |
| Markdown, C#, MSBuild, PHP, Ruby, Java, Kotlin, Dart, `go.mod` | Replaced with U+FFFD; the file keeps its edges |
| Python | The same when a comment on line 1 or 2 names another encoding (`# -*- coding: latin-1 -*-`); otherwise unread |
| Go (`.go`), Rust, Swift, Elixir, `Cargo.toml`, `composer.json`, YAML | Unread |
| UTF-16 with a byte order mark: Markdown, C#, MSBuild | Decoded |
| UTF-16 in any other of these files | Unread |

A Markdown page that still cannot be read (locked, gone, or broken UTF-16) loses its
links. `dependents` and `dependencies` name it in `diagnostics` as
`unreadable-markdown`, and test plans select the tests that depend on it.

A rule that reads C# source itself does not decode UTF-16. Save such a file as
UTF-8 when a rule has to check it.

An import or a declaration whose own name contains such a byte does not resolve.

An unread file has no edges, so its dependents and tests can be missing from a
result. `dependencies` and `dependents` name it in `diagnostics` with kind
`unreadable-source` (`unanalyzable-go-source` for a Go file, unless the query
follows only HTTP, route or queue edges), and `tests plan`,
`tests impact` and `impacted-checks` name it in `warnings` with type
`unreadable-source` (`python-fixture-unanalyzable` for a Python plan). Vitest,
Playwright, Jest, Bun, Node, Swift, and .NET plans also emit
`unreadable-source` when an unreadable backend or queue file could affect
unselected tests through HTTP, route, queue, or process edges. Save the
file as UTF-8, declare its encoding, or fix its permissions, then run the
command again.

An unread file is not named in these cases:

- An unread Swift file is not reported as `unreadable-source` by `dependencies`,
  `dependents`, or plans. An unread `Package.swift` is still named, as
  `swift-manifest-incomplete`.
- A language plan names only files of its own language and queue sources.
  Vitest, Playwright, Jest, Bun, Node, Swift, and .NET plans omit unreadable
  backend and queue files that cannot change the plan (for example when no
  unselected tests remain, no cross-language edge connects to that backend, or
  the change does not reach it).
- `check` rules that follow the graph, such as `forbidden-dependencies`, do not
  name it. They can miss a finding behind it.
- A `Cargo.toml` that can be read but not parsed is not an `unreadable-source`.

## Dynamic import()

String-literal `import("...")` expressions are tracked as `dynamic-import` or `conditional-dynamic-import` edges under `--relationship import`. Non-literal expressions are not graph edges.

```ts
const mod = await import("./heavy-module.mts"); // tracked
const other = await import(moduleName); // NOT a graph edge
```

`no-mistakes resolve-check` still lists those computed specifiers with
`status: "unresolved"` and `computed: true`, so fail-closed consumers can see
them without an `rg` scan.

**Workaround for graph traversal of non-literals:** `rg "import\\(" src/` to find call sites.

`--relationship route-import` uses the same literal-only resolution, but is
more conservative about execution: it retains literal dynamic imports inside
functions even when the ordinary import graph cannot prove that the function
is called. It also includes runtime static imports/re-exports and excludes
type-only imports and `require()`.

## `new URL("./file", import.meta.url)`

A literal relative URL with a direct `import.meta.url` base is a `resource` edge to the
file it names, for example a worker script or an image. `--relationship resource`
selects it, and an unfiltered traversal includes it. A `.js` URL also has an edge to the
TypeScript source that emits the file, whether or not the `.js` file exists. Write the
URL as `new URL("./file", import.meta.url)`. `new globalThis.URL(...)`, a base stored
in a variable, a computed path, and a worker path without its extension give no edge.

A path without `./` or `../` is looked up beside the module, then through the tsconfig
`paths` and `baseUrl` of the module, then as a workspace package. The first place that has
the `.js` file or its TypeScript source is used. A file of an installed package gives no
edge, and neither does an alias that only the bundler config declares: declare it in
tsconfig `paths` too.

## JSON type imports

Use `--relationship import-type` for erased JSON imports and re-exports.
The selected tsconfig's `resolveJsonModule` overrides the TypeScript 6 default
(enabled for bundler resolution, Node20 and NodeNext). Runtime JSON reads
remain visible under `--relationship asset` even when the option is false.

## CJS require()

String-literal `require("...")` calls, including expression-free templates such
as ``require(`./mod`)``, are tracked under `--relationship import` and
`--relationship import-require`. The edge is `require` when the call graph proves that
the call runs, and `conditional-require` in a test or hook callback, a `module.exports`
function, a class method, or another scope that only an outside caller runs. An
unproven `require()` of a workspace package or a JSON file has only the
`conditional-require` edge, not `workspace` or `asset`. TypeScript
`import x = require("./mod")` is a `require` edge. Node's `createRequire`
uses its own base for relative source and JSON paths. Use a direct call or
bind the loader with `const`. Use `--relationship asset` for JSON reads and
`--relationship import-require` for source loads and `.resolve()` lookups. Bases include `import.meta.url`, unshadowed
`__filename` and static file URLs. Check `importers` for
`computed-created-require` when the base or target is unknown.
A shadowing local function or reassigned binding gives no loader edge.
Non-literal calls are not graph edges. `resolve-check` reports them as unresolved
computed imports.

**Workaround for graph traversal of non-literals:** `rg -F 'require(' src/` to find call sites.

## package.json#exports subpaths

For workspace packages, exact subpath entries and single-`*` patterns are resolved. More complex export maps are not.
`resolve-check` uses this same visible workspace resolver: missing or blocked
subpaths of recognized workspace packages are `unresolved`, while third-party
and unmatched package names remain `external`.

```json
{
  "exports": {
    ".": "./src/index.mts",
    "./utils": "./src/utils.mts",
    "./*": "./src/*.mts"
  }
}
```

Use the opt-in `package-json-export-target-prefix` rule with `check` to catch
missing `./` prefixes on direct and conditional Node export targets before
any import site or build output exists.

**Workaround for complex export maps:** `rg '@scope/pkg/'` to find importers.

## Bare npm specifiers

Imports of non-workspace npm packages (`express`, `react`) are represented as
terminal module nodes. Their installed `node_modules` source is not parsed.
Node built-ins such as `node:path` are ignored rather than represented as module
nodes.

This is usually fine — external packages are not project files. If you need to find all consumers of a specific external package, use `rg 'from .express.'`.

## Non-TS/JS files in the graph

TS/JS `import` edges only traverse `.mts`, `.ts`, `.tsx`, `.mjs`, `.js`,
`.jsx`, `.cts`, and `.cjs` files. Configured language frontends are a different walk: Python, Go,
Rust, Ruby, PHP, Java, Kotlin, Elixir, Dart, Swift, and .NET files emit their
own edge kinds inside the packages listed in `.no-mistakes.yml`. Query those
with `dependents --relationship python` (or `go`, `rust`, `ruby`, `php`,
`java`, `kotlin`, `elixir`, `dart`, `swift`, `dotnet`) and
`tests plan python|go|cargo|rails|php|java|kotlin|elixir|dart|swift|dotnet`.
Use the graph first. Keep `rg` for unsupported dynamic forms those
frontends skip, such as `importlib.import_module(module_name)` or a
computed Flask/FastAPI route.

For Elixir, a full module name works in a call, capture, struct or a
module argument such as `apply(Shop.Price, :of, [1])` without an import. `alias Shop` followed by `Shop.Price.of(1)` still
selects `Shop.Price`. A literal prefix alias such as `alias Company.Shop`
or `alias Company.Store, as: Shop` redirects the reference within its
block. A branch-local alias ends before the next branch. Use
`Elixir.Shop.Price` to bypass local aliases and name `Shop.Price` directly.
A later alias can use an earlier alias as its target. Parentheses preserve
the surrounding scope. In a group such as `alias Company.{Shop, Warehouse}`,
each member binds its own prefix in the same scope. A generator alias
in `with` or `for` reaches the body and ends before `else` or the next
expression. `as: Elixir.Store` binds the short name `Store`. A `require`
directive binds a prefix only with an explicit `as:`. Branch bodies have
their own scope, including an explicit `[do: ...]` branch on `if`. Ordinary
keyword values share the surrounding scope. Custom macros can introduce
scopes that syntax alone cannot identify.

A Rust method call (`store.read()`) does not always lead to the file that holds
the `impl` block, and neither does a name inside most macro arguments. Before
you treat an empty Rust `dependents` answer as complete, read its `diagnostics`
for `unplaced-rust-name`, which names a file in another crate that may use one
of these names, and search for the method name with `rg`. A name that leaves no
such entry can still be missed. The full list is in
[Rust names](docs/graph-edges.md#rust-names).

A shared name does not link a Rust or Go file to a package it cannot use: Rust
needs the package in its Cargo dependency closure, unless that closure cannot
be proven, and Go needs an import. Between two connected Rust crates a name
links only along what the file writes: see
[Names that repeat](docs/graph-edges.md#names-that-repeat). A Go folder with no `go.mod` at or
above it, or whose nearest one names no module, is matched by the end of the
import path, so it can be linked by an import that only shares that end.

A Rust package that compiles a file of another package, through `include!`,
`#[path]` or a manifest target, keeps its links to that file. When the path or
a re-export that the file uses cannot be followed, there is no edge: look for `unread-rust-include` in
`diagnostics`, for `uncertain: true` in `dead-exports`, and for `unread-include`
in `call-sites` and in the warnings of `signature-impact`, and open the file they
name. Do not delete an uncertain export before that. If an expected edge is
missing, check that each Rust crate under `tests.rust.packages` has its
`Cargo.toml` and lists the dependency; the dependency itself need not be listed
there. See [Names that repeat](docs/graph-edges.md#names-that-repeat).

Markdown files, CI YAML workflows, Terraform/OpenTofu, and process spawn
configs participate via their own edge kinds (`md`, `ci`, `workflow`,
`terraform`, `process`) and are not walked for TS/JS import-style edges.

For GitHub Actions, configure
[`github-actions-job-timeouts`](rules/github-actions-job-timeouts.md)
with `rejectJobAtOrAboveStepSum: true` to keep the job deadline below the sum
of at least two steps' supported literal timeout bounds. Every step needs a
supported literal bound for that comparison; conditional and matrix steps
count, while reusable-workflow calls and composite internals are not expanded.
`allow` entries only adjust caps and cannot bypass the sum check.

Use [`github-actions-job-permissions`](rules/github-actions-job-permissions.md)
to find jobs that inherit explicit workflow-level token write permissions,
including `id-token: write` and reusable-workflow callers. Set
`options.requireWorkflowPermissions: true` to require an explicit workflow
permissions declaration even when every job declares one. The rule does not
guess repository or organization defaults; unresolved permission declarations
follow the shared `unanalyzable` policy.

Use [`github-actions-secret-allowlist`](rules/github-actions-secret-allowlist.md)
to restrict `${{ secrets.* }}` references and `secrets: inherit` per workflow
or `workflow#job`. Only YAML secret expressions (and local composite actions
called by governed jobs) are checked; secrets read from an inherited process
environment inside external scripts are out of scope.

Use [`github-actions-consistent-action-pins`](rules/github-actions-consistent-action-pins.md)
to require every `.github/workflows/**` and `.github/actions/**/action.{yml,yaml}`
reference to an action (`owner/repo[/path]@<sha>`) to pin the same commit SHA.
Local `./` actions, `docker://` refs, and non-SHA tag/branch refs are excluded.

**Workaround:** `rg` for prose, comments, and file types with no graph domain.
Use `importers` for direct TS/JS imports. Add `--tests` for transitive test impact.

## Inline type qualifiers

`import { type X } from "./types"` is tracked as a `type-import` edge. Mixed imports such as `import { type X, Y }` are tracked as regular `import` edges because the module contributes a value binding.

## Namespace imports and symbol queries

In a `no-mistakes dependents <file>#SYMBOL` query, `import * as ns from '...'` counts for the members the file reads as `ns.name`. It counts for every symbol when the module is passed on whole (including `const { a } = ns`) or read in a way that is not recognized. To verify that such a file uses a specific symbol, search it with `rg`.

## Route, HTTP, queue, process, and selector dynamics

Static literals produce graph edges:

```ts
router.push("/settings");
await fetch("/api/users");
await queue.add("sendWelcome", payload);
spawn("scripts/seed.mts", []);
page.locator('[data-testid="submit"]').click();
```

Dynamic values are skipped or reported as unsupported:

```ts
router.push(`/users/${id}`);
await fetch(`/api/${resource}`);
await queue.add(jobName, payload);
consumer.subscribe(Pattern.compile("mail\\..*"));
spawn(scriptName, []);
page.locator(`[data-testid="${id}"]`).click();
```

### Process launch forms

A launch anywhere in a file is a `process` edge to the script it starts:

- `exec`, `execSync`, Playwright `webServer.command` and `` Bun.$`...` ``: the
  first file in the literal command, whatever program it names.
- `fork("worker.mjs")`, and `spawn`, `spawnSync`, `execFile`, `execFileSync`,
  `Bun.spawn`, `Bun.spawnSync` with a script path as the command or a runtime
  followed by a literal argument array.
- Runtimes: `node`, `process.execPath`, `electron`, `zx`, `babel-node`,
  `nodemon`, `tsx`, `esno`, `jiti`, `ts-node`, `ts-node-dev`, `vite-node`, `bun`,
  `bash`, `sh`, `zsh`, `dash`, `ash`, `ksh`, `deno`, `python`, `python3`,
  `ruby`, `perl`, `vitest`, `jest`, `mocha`, `playwright test`, also behind
  `npx`, `bunx` or `bun x`, `pnpm`, `yarn`, `npm exec`, `uv run`, `env`,
  `cross-env`, `dotenv`, `nice`, `time`, or `timeout`.
- A subcommand that runs or builds the file counts (`deno serve`,
  `deno compile`, `vitest bench`, `node inspect`); one that only reads it does
  not (`deno lint`, `deno check`).
- In a `Bun.spawn` array `process.execPath` is Bun. An unlisted program that
  stands in front of a runtime (`c8`, `bundle exec ruby`) runs it, and an
  unknown value after a flag (`"--timeout", String(ms)`) is that flag's value.
  `spawn` and `execFile` arrays read neither (they read only the listed
  runners and wrappers above).
- Modules named by `--import`, `--require`, `--loader` or `--preload`, and test
  runner configs, get an edge too. `cwd` is read from the options object.
- A flag that changes the folder is applied to the files that follow it:
  `uv --directory`, `env -C`/`--chdir`, `pnpm -C`/`--dir`, `yarn --cwd`,
  `bunx --cwd` and `bun --cwd`, on top of the launch's own `cwd`. A folder
  that is a variable, a computed value or an absolute path gives no edge, and
  the launch is reported as `unreadable-launch-folder` when it names a file.
  Test planning (`tests plan`, `tests impact`, `impacted-checks`) still selects
  the tests behind the launch: it guesses a link to every file the launch could
  name, one whose path ends with the name. Such a selection has
  `unreadable-launch` in `via`, and `tests plan` and `impacted-checks` also warn
  when a changed file could be the named one. `dependencies` and `dependents`
  never show the guessed link. Write the folder as a literal relative path to
  drop the guess.
- In a command string a folder ends at the first shell operator. A folder flag
  behind a wrapper (`cross-env`, `dotenv`, `env`, `npx`, `nice`, `time`,
  `timeout`, or an unlisted wrapper whose own flags do not take a path-like
  value, with or without `--`) or in a later command after a shell operator
  (when no earlier command already names a path-like argument other than `cd`
  or `pushd`) is applied to the files that follow it, and reported as
  `unreadable-launch-folder` when the folder cannot be read. `cd` and `pushd`
  are not followed (inside a `(...)` group they count until the matching `)`
  closes the group); a later command that launches a script (a known runtime, a
  script extension, or a directly run relative path, including behind `exec`,
  `nohup`, `sudo` without flags, or `{ ...; }`) is reported as
  `unreadable-launch-folder`, while absolute paths (such as `/usr/bin/docker`)
  and non-script arguments (`cd web && eslint .`,
  `cd web && eslint --ext .ts .`, `cd web && rm -rf ./dist`,
  `cd web && cat package.json`) stay silent. `sudo` with flags (such as
  `sudo -E ./start`) is not read, and `$(...)` / backtick substitutions are
  read separately without an outer `cd`.
- A launcher passed in as a parameter counts, as in `({ exec }) => exec(...)`.

No edge: a script that is not a literal, inline code (`-e`, `-p`, Python `-c`),
a Python `-m` module and what follows it, a launch whose folder
flag is a variable, a computed value or an absolute path, a package script or
task (`bun run build`, `deno task build`), or another program in an array
(`git`, `eslint`). An unreadable command or a spread before the script also
gives none for `spawn` and `execFile`; `Bun.spawn` keeps the edge. A script
behind an unlisted program that takes it directly has no edge in an array; name
the runtime to get one.

Shell `-c` gives no edge in a `spawn` or `execFile` array. A `Bun.spawn` array
or a command string still links a `-c` argument that is a script path.

Only the first file of a run that names several is linked, so
`node --test a.test.mjs b.test.mjs` and `vitest run a b` link `a` alone.

Use `rg` for dynamic call-site discovery and prefer static literals when the
relationship should be visible to agents. Supported Kafka static topic literal
forms in TypeScript, Python, Go, Rust, Ruby, PHP, Java, Kotlin, Elixir, and
Dart are `queue` edges. Go backtick strings are supported. Runtime topics,
regex subscriptions, and unsupported literal forms produce no edge.

In TypeScript and JavaScript, positional `.send("...")` calls on proven
non-Kafka receivers (HTTP reply chains, known non-Kafka packages/globals,
local classes with no Kafka base, object literals, `ClientTCP`, and
`Transport.TCP` factories) produce no edges or diagnostics.
For HTTP chains such as `rep.code(201).send("orders")`, the root must be
an identifier named `res`, `reply`, or `response`, or have a type that resolves
to `FastifyReply` from `fastify` or `Response` from `express`. This includes
typed fields such as `this.res`. An untyped `this.res` remains a possible send. When a receiver is
undecided (untyped parameter, `any`, `unknown`, unknown member or method result, local re-export, imported
instance or factory, external base class, or `ClientProxy` without a local
`Transport.KAFKA` assignment) or a later spread or computed key may override `topic`,
`topics`, or `transport`, `queues check` emits a `KafkaGap` warning only when
a matching Kafka worker on that queue consumes the topic (or a matching Kafka
producer exists for `.subscribe()`), withholding only that Kafka queue's
`unmatched-worker` or `unmatched-producer` finding and following
`queues.unanalyzable` in aggregate `check`. The dependency graph, test plans, `queues edges`,
and `queues related` retain possible edges for matching topics, including
uncertain subscriptions. To clear the abstention, type
the receiver directly as `ClientKafka` / `ClientKafkaProxy` (or a known
non-Kafka type for replies/sockets), avoid local re-exports or external base
classes for Kafka clients, and place spreads and computed keys before explicit `topic`,
`topics`, or `transport` properties.

Swift, .NET, Java, Kotlin, Elixir, Dart, and Rust frontends record no
language-specific queue jobs. The shared Kafka scanner checks configured
globs for supported literal shapes; language-specific shapes apply only to files with that language's extension.
The language-specific status cells are declined.

For TypeScript and JavaScript queue edges, `<name>.add(...)`,
`<name>.addBulk([{ name }])`, `<name>.addBulk(list.map(callback))`, and
`new Worker("queue", handler)` are read from any expression or statement,
including an optional call `<name>?.add(...)`. A local declaration or parameter
that hides an imported name gives no producer in the graph; test planning still
counts such a call in a test file, because a test can pass the queue in.
Not read: a receiver that is not a plain name (`this.queue.add()`,
`queues.email.add()`), `new ns.Worker(...)`, any other `addBulk` argument (a
variable that holds the list, `list.map(callback).filter(...)`, `flatMap`), a
`map` callback passed by name, and a queue or job name that is not a string
literal. Only the factory call that defines a queue also reads a name from a
top-level `const` string of its file; `new Worker(NAME, handler)` is not read.

An enqueue through an import that does not show which queue of a definition file
it is, such as a `let` or a wrapped queue, counts for every queue of that file,
so it can reach processors that it never runs.

Text-based Playwright selector edges are approximate. Prefer exact configured
test ID attributes and literal locator values for strong route/component
coverage.

### Route references and backend registrations

Frontend route references (`route` edges) and backend route registrations are
read from any expression or statement: inline JSX handlers, `try`, `switch`,
loops, `await`, `new Promise`, callbacks, class members, and exported arrow or
default functions.

A name is followed by scope. A parameter or local declaration that reuses the
name of a router, `redirect`, axios object, route helper, or backend register
object hides it, so calls on it give nothing. All cases of a `switch` share one
scope. Known limits:

- Only a route helper declared at file level or imported is followed. A helper
  declared inside a function or block gives no link, and it hides a helper of
  the same name there. In two places the link to the file-level helper wrongly
  stays: inside the body of another route helper, and in a function that
  declares the name with a `var` in a loop, in a `switch` case, or two or more
  blocks deep, after that loop, `switch` or block.
- A register object that is a function parameter, as in
  `(app) => app.get("/users", handler)`, or is declared inside a function, gives
  no route. Declare the object at file level and do not shadow it where the
  routes are registered.
- A call on the register object with exactly one argument that does not start
  with `/`, such as `app.get("env")`, reads a setting and is not a route.
- Any call named `fetch` with a local path counts, including a local wrapper or
  a parameter named `fetch`.
- A method named `fetch`, as in `client.fetch("/admin")`, is read as a request
  too, awaited or not.

`check` can follow cross-module type re-exports with `no-placeholder-never-type-reexports` and JSX component props with `playwright-consistent-component-attribute`. Unresolved exports and opaque spreads use the configured `unanalyzable` policy.

`check` can run the opt-in `react-no-nested-buttons-and-links` rule for native buttons and links in selected JSX and TSX files, following shared components that render their own `children` inside a button or link. Dynamic destinations, uncertain placements, unresolved or ambiguous component imports, and uses in files the rule does not select are routed through `options.unanalyzable`.

`check` can run the opt-in `react-no-shared-pending-id` rule for React lists that guard concurrent row mutations with one shared scalar `useState` value, following local custom hooks and parent-to-child prop wiring. Unresolved package hooks and escaping setters are routed through `options.unanalyzable`.

`check` can run the opt-in `no-fresh-idempotency-key-in-retry` rule for fresh idempotency keys generated inside configured retry callbacks, following bindings, local aliases, barrel re-exports, and helper calls up to depth 4. Opaque callbacks, mixed helper returns, dynamic keys, conditional fallbacks, spreads carrying fresh values, escaping producer references and expressions beyond six steps route through `options.unanalyzable`. Header methods need a known receiver. Lazy initialization only protects storage retained across attempts.

`check` can run the opt-in `swift-no-unguarded-darwin-import` rule on configured
portable Swift test paths. It flags unconditional `Darwin` imports. Only
`#if` and `#elseif` conditions the rule can verify count as guards. The rule
classifies imports in branches without a provable guard as unanalyzable.

`check` can run the opt-in `queue-rate-limit-error-delay` rule for configured
rate-limit error exports (`options.targets`). It flags missing, `undefined`,
non-finite, non-numeric, or non-positive delays, and routes spread arguments,
non-closed options objects, and unresolved matching callees through
`options.unanalyzable` (`report` by default, or `advise` / `ignore`).

## Structural / AST-pattern blast radius — use `ast-grep`

`no-mistakes` answers **graph-aware** and **config-aware** queries. It does not
ship a structural pattern matcher. For a pure structural blast-radius question —
matching an AST shape regardless of the import graph — reach for
[`ast-grep`](https://ast-grep.github.io) directly. Example: "which `.tsx` files
have `onClick` on a non-`button` element?"

```sh
# Find JSX elements with an onClick handler (then filter by hand / tighten the pattern).
ast-grep --lang tsx --pattern '<$EL onClick={$$$} />'

# Or a quick textual approximation with ripgrep when ast-grep is unavailable:
rg -l --glob '*.tsx' 'onClick='
```

Use `no-mistakes` instead when the question needs the dependency graph
(`effects`, [`rsc-callers`](impact-recipes.md#rsc-caller-impact), `dependents`) or project configuration
(`data-pw`, [`registry-extension`](lightweight-queries.md#registry-extension-file)). Use `ast-grep` when the question is purely
"which files contain this syntactic shape?"

For repeated query or cache calls hidden in helpers, enable
[`query-reached-per-item`](rules/query-reached-per-item.md) with
explicit effect families. It traces resolved per-item calls; dynamic targets
cannot prove sink reachability. Use configured batch exemptions and reviewed
callsite allowlists for rollout. For proven sequential page reads in counted,
capped cursor loops, opt in to `options.exemptCappedCursorPageReads: true`;
other calls and unproven dependencies remain reportable. It defaults to false.
For a reviewed function-specific allowance, combine `file`, `function`, and
`callee` so other functions in the same file continue reporting.
CLI and async `check()` share the rule. Set `options.languages` to run the
per-item check for Python (Ruff), Rust (syn), and Go, Ruby, PHP, Java, Kotlin,
Elixir, Dart, Swift, and C# (Tree-sitter). Each name needs its configured `tests` root. Omit
`languages` to keep the TypeScript-only check. The `call-sites` query stays
TypeScript-only.
Receiver targets retained as possible still participate when a newly recovered
escape adds unknown evidence; a match does not prove one runtime callee.
Escaped-array history uses source offsets, which can differ from execution order
for hoisted functions.

For separately compiled HTTP/queue payloads, opt in to
`declared-payload-compatibility` and run `check --root <workspace> --format json`.
It compares explicitly paired JSON Schema declarations, including required
properties, primitive enums, and nested objects/arrays. Unsupported keywords and
missing declarations are unproven findings. A passing declaration check does
not prove runtime endpoints adopt the schemas.

Use [`container-image-policy`](rules/container-image-policy.md)
to enforce `options.allowedRegistries` and optional `@sha256` digest pinning
across workflows, composite actions, and configured Dockerfiles. Unlisted
`${{ ... }}` workflow expressions and unresolved Dockerfile `ARG` expansions
follow `options.unanalyzable`.

Use [`dependency-license-policy`](rules/dependency-license-policy.md)
to audit local dependency license reports at `options.inputPath` (`options.inputFormat`: `pnpm`, `npm-query`, `yarn-table`, or `cyclonedx`) against
denied SPDX IDs/prefixes, `options.licenseAliases`, and reasoned
`options.exceptions` with no network lookups. Missing or malformed JSON input
follows `options.unanalyzable`.

Use [`package-json-no-exact-versions`](rules/package-json-no-exact-versions.md)
to audit package manifests without a lockfile or network lookup. A selected malformed or unreadable `package.json` follows `options.unanalyzable`; non-semver or non-registry specifiers are outside this rule rather than uncertain input.

Use [`docker-build-secrets`](rules/docker-build-secrets.md)
to report secrets reaching Docker image layers through `build-args:`,
`--build-arg`, or Dockerfile `ARG`/`ENV`. Secret files copied into an image via
`COPY` are out of scope. Direct workflow and script inspection covers POSIX
shells only (non-POSIX shells such as `pwsh` may be skipped). Only configured
`options.secretNames` are matched in Dockerfiles and plain `--build-arg` names;
unlisted names such as `TOKEN` without a `${{ secrets.* }}` expression are
not reported.

Use [`github-actions-reusable-workflow-permissions`](rules/github-actions-reusable-workflow-permissions.md)
to compare local reusable workflow requests against the grant on each calling
job. Declare caller grants explicitly when repository defaults are unresolved.

Use [`github-actions-runner-policy`](rules/github-actions-runner-policy.md)
to enforce exact runner label allowlists, per-workflow `exactLabelJobs`,
`requiredJobs`, and `restrictedLabels`. Static `strategy.matrix` `runs-on`
candidates are resolved; dynamic `runs-on` expressions follow `unanalyzable`.

For `github-actions-local-action-checkout`, move a covering unconditional root
checkout of the current repository before each unprepared local `uses: ./path`.
Readiness is per action path and per job; an unconditional foreign root checkout
invalidates every path. Conditional, nonroot, and noncovering self checkouts
preserve the previous state. Use `check()` or an `analyzeProject()` check report for repeated
in-process queries. See the [rule reference](rules/github-actions-local-action-checkout.md).

For `github-actions-no-required-pr-path-filters`, declare the workflows that supply
required PR checks in `options.workflows` and select work inside those workflows.
See [the rule](rules/github-actions-no-required-pr-path-filters.md).

For `github-actions-run-command-policy`, declare `options.commands` with the
exact command tokens, `valueFlags`, `whenAnyArgs`, `requireArgs`,
`requireAnyArgs`, and `forbidArgPatterns` to enforce, or
`options.requireWrapper` to require a wrapper around every external command. Commands the shared
script parser cannot analyze statically include dynamic commands, unterminated
shell constructs, and bodies beyond the shell nesting limit. The same
unanalyzable policy handles unreadable selected workflow files and invalid YAML.
The default is `advise`. Set `options.unanalyzable: report` for findings or
`ignore` to omit these diagnostics. See the [rule reference](rules/github-actions-run-command-policy.md).

For `github-actions-workflow-script-paths`, declare `options.scriptDirs` with
the literal repository-relative script directories to require inside each
path-filtered workflow's `paths` / `paths-ignore` filters. Unprovable triggers,
dynamic commands or script paths, and unreadable local composite actions abstain
with an advisory diagnostic unless `options.unanalyzable: report` is set. See
the [rule reference](rules/github-actions-workflow-script-paths.md).

For `dependabot-cooldown-policy`, set `options.minimumDays` and run
`check --root <root> --format json`. Add `cooldown.default-days` and raise
any explicit SemVer cooldown below the floor in `.github/dependabot.yml`.
Repair YAML when the rule appears in `incomplete`, then rerun the check.
See the [rule reference](rules/dependabot-cooldown-policy.md).

For `terraform-iam-no-undocumented-wildcards`, scope `check` to the
Terraform or OpenTofu files that declare AWS IAM policy documents. Replace
wildcard grants with explicit resource ARNs or explain a required wildcard in
a suppression beside the `resources` attribute.
See the [rule reference](rules/terraform-iam-no-undocumented-wildcards.md).

For `no-cross-package-relative-imports`, scope the rule to the importing files
that belong to declared workspace packages. Use `options.allow` to specify
deliberate pairs of `importer` and `target` package name globs. Replace other
cross-package relative imports with a declared dependency and a public package
specifier. Same-package relative paths are decided from their normalized path
before resolution. Computed and unresolved cross-package relative imports follow
the shared `unanalyzable` policy (`advise` by default, `report`, or `ignore`);
make the specifier literal or use `resolve-check` to diagnose resolution.
See the [rule reference](rules/no-cross-package-relative-imports.md).

## Swift files that cannot be parsed

`no-mistakes could not parse this Swift file` means that a rule could not
check the whole file. Run the Swift compiler on it first:

- It does not compile: fix the syntax error.
- It compiles: the parser does not know a form in it. The usual forms of the
  value `()`, such as `.success(())` and `return ()`, are read. Some are not,
  for example an array that starts with it, `[()]`, a block or closure that
  holds only it, `{ () }`, the pattern `case ():` and `() == ()`. Write
  `Void()` for a value, and `case _:` for the pattern. This list is not
  complete.

## Fact extraction failures

`check` isolates an unwinding panic during a single file's fact extraction.
Its facts are discarded; other files continue. An unsuppressible `incomplete`
entry with consumer `fact-extraction` names the file and panic message, and the
CLI exits 1 even without ordinary findings. Report that analyzer bug instead
of treating the partial report as complete. The async Node check APIs expose
the same existing `CheckFailure` shape. Discovery, resolution, graph building,
check execution, and process aborts remain outside this boundary.
