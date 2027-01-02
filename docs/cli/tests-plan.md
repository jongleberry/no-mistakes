<!-- cspell:ignore haml jbuilder resx Robolectric -->

# `no-mistakes tests plan`

TypeScript's `moduleSuffixes` can select `Button.ios.tsx` for `./Button`
while Vitest or plain Jest loads `Button.tsx`. A change to either file can
affect a test. Plans follow both the compiler target and the target found
without the suffix list, including directory indexes. This also applies
through intermediate imports. Other siblings such as `Button.android.tsx`
do not become dependencies just because they share the basename.

An Angular `fileReplacements` entry changes what a test loads, but only in the
build that declares it. A change to a replacement file selects the tests that
import the original file when an `@angular/build:unit-test` run uses that
build: the test's own `buildTarget` (the development configuration when
omitted), its configuration and the build's `defaultConfiguration` decide. A
spec outside every such run, such as one run by Karma, Jest or a Vitest
configuration of its own, never gains a replacement. When a manifest cannot be
read, a warning (`angular-config-unreadable`) says so and the selection keeps
the tests the ordinary imports reach without guessing replacement edges. When a
unit-test target's build cannot be resolved, a warning
(`angular-build-unresolved`) says so and the plan follows every
`fileReplacements` array declared on the build target it names.

Long lists of files in planner warnings show the first five sorted paths,
the remaining count and the total. The full list is available with
`--full-warning-files` without changing the selection policy.

An unfinished TypeScript or JavaScript edit can hide a path to a test.
A `source-parse-error` warning names the file even when the selection is empty.
Recovered imports still select tests. The warning alone never selects a full suite.

An `incomplete-checkout` warning counts missing tracked JavaScript and
TypeScript sources in the plan's ordinary discovery scope. Python and Cargo
plans count missing tracked `.py` and `.rs` sources in their configured
packages respectively. The plan counts these files as skipped. An empty
selection can mean that Git left out a test or an intermediate import.

In project mode the warning covers project seeds and matching runner tests.
It can miss a shared module outside all project roots that only enters the
plan through imports. The count also omits files under built-in exclusions
such as `fixtures/` and build output, even with `filesystem.followBuildOutput`
enabled. Directory membership alone cannot establish which omitted files the
import graph would reach.

In a partial Git clone, `--base` and `--from-git-diff` still let Git fetch
missing objects so the unified diff stays complete, and print one short note
on stderr saying that Git may download missing objects. The note is omitted
from JSON `warnings` and from full clones.

Vitest commands run in a subshell when a config declares a working directory.
The JSON target records that root-relative directory in `cwd`. Its config and
test arguments are relative to that directory. Test identities stay relative
to the repository so they still match changed files.

For configured Go and Rust roots, `omitted-server-route` names the file and
line of an unresolved registration. FastAPI uses `fastapi-route-unresolved`.
These warnings apply when a changed file or a file on a selected test's
path is the registration, an affected handler, or a possible client. A
matching HTTP method and path suffix can identify a possible client when
the prefix is unknown. A root route (`/`) under an unknown prefix cannot
identify its clients through this suffix match: `/v1` and `/v1/users` have
no suffix equal to the root pattern, so only the registration and handler
files carry the warning. For an unreadable FastAPI include target, possible
handlers belong to routers without a known include in the configured Python
package. For an unreadable Rocket list, they are unmounted attribute handlers
in the same Cargo target or its package library. This warning alone selects
no extra tests.

When a Fastify prefix hides a changed handler, the plan follows possible
links from configured clients so their tests remain eligible. The
`omitted-server-route` warning explains why the plan includes these links.
<!-- cspell:ignore testdata -->

The plan identifies tests relevant to a change. It records selection reasons and
fallback decisions so reviewers can judge the scope of the proposed run.

SvelteKit route modules (`+page.svelte`, `+page.ts`, `+page.server.ts`,
`+layout.*`, `+server.*`, `+error.svelte`), route groups, `[param]`,
`[[optional]]`, `[...rest]`, matchers (`[id=int]`), `[x+2e]` escapes,
`+page@layout` resets, hooks, and imports from `.svelte` route components
connect to Playwright specs through page visits (`page.goto`, link clicks,
URL assertions, and configured `navigationHelpers`), including `+server.*`
endpoints reached via a page visit. `request.get(...)` and other
`APIRequestContext` calls are not linked. Custom `kit.files.routes`,
`kit.files.hooks`, and `kit.paths.base` values are read from `svelte.config.*`;
unreadable values emit `playwright-sveltekit-config-unreadable` and widen the
plan rather than dropping pages.

A Vitest consumer can run a different workspace entry from the one Node or
TypeScript selects. Test plans and impacted checks keep the consumer when
any project that runs it reaches the changed file through package exports
or private `#` imports. If the mode or condition list is uncertain, more than
one branch can matter. Ordinary dependency and resolution queries retain
their own answers.

When a JavaScript workspace has no root runner config or explicit Vitest
selection, the repository plan combines package runs. Each workspace member's
`vitest.config.*` takes precedence over its `vite.config.*`. The plan also
loads the package's `vitest.workspace.*` and `vitest.projects.*` files so it
includes tests selected only by a project array. Inferred commands run from
the package directory so relative test and setup paths work.
Filename discovery still covers tests outside those packages. A package can
run additional configs, so the planner keeps unmatched filename candidates
and reports `vitest-filename-fallback` when it selects one in that package.

If the planner cannot resolve a package's typecheck settings, it reports
`test-config-fallback` so callers can run the full project. Strict mode can
fail the plan even for an unrelated change. This applies to inferred and
explicitly listed package configs.

Vitest plans exclude a test only when every module path from that test (and its
guaranteed `setupFiles`) to a changed file is blocked by a proven top-level
hoisted `vi.mock` replacement with an isolated factory, or comes solely from a
compile-time-erased `vi.mock(import(...), factory)` reference. Tests remain
selected when a path uses `vi.unmock`, `vi.doMock`, `vi.importActual`,
`vi.resetModules`, `require()`, a partial mock factory, a shadowed or
non-`vitest` `vi` binding, a renamed or computed mock call, a detached or
computed `vi` reference, a conditional or nested mock call, a `globalSetup` or
`ProcessSpawn` dependency, a resource read, a deleted file, a typecheck test,
or an unmocked project sharing the same test file. Test-file mocks never block
earlier `setupFiles` dependencies. When an alternate unmocked path exists,
the plan keeps the test and reports that unmocked path.

Vitest aliases connect tests to the files the runner actually loads. When
part of an alias table is unreadable, the plan warns and widens selection
for source and Vite-importable asset changes it cannot otherwise trace.
Other formats, such as Markdown or YAML, do not widen the plan through this
fallback, even when imported with `?raw`, `?url` or a plugin.
Readable entries still select their own tests, so an unrelated project need
not run.

A Vitest project that calls Storybook’s `storybookTest` plugin runs the
stories listed by its Storybook main file within the configured `test.dir`.
Literal exclusions still apply when another entry is computed, and the plan
warns about the unread entry. A component edit can select both
its jsdom test and a browser story, each in its own project. Changing main or
preview selects the stories for that configuration. Static Vite `resolve.alias` entries configured by `.storybook/main`'s `viteFinal`
(and array-form `resolve.alias` entries in Vitest configs) are followed per
importing story, and setup traversal withdraws the config module's base
`module-url` `resource` edge only when every affected project matches each URL
call on that target to an inline replacement and emits a mapped import for every
alias targeting the same resolved file (resolved with the mapper's extension and
directory-index rules). Names inside `viteFinal` and helpers resolve in the
lexical scope where each expression was written, and literal arguments passed to
alias helper functions are bound to their parameters. Package aliases (which
installed dependencies may import outside the project walk), relative
replacements, aliases with no emitted mapped import, shared replacement
constants, shadowed local bindings, entries whose `find` pattern cannot be read
(including partial `.map()` lists and computed object keys), unread alias forms,
regexes with flags, and real file reads keep their `resource` edge and continue
selecting all stories. When story patterns or
test tags are uncertain, the plan warns and retains known candidates.
A repository with `testPlan.unresolvedConfig: error` can now fail on an
unreadable Storybook pattern or tag filter. Only tags on the default meta,
an exported story object or the default preview object affect discovery.
A component's `args.tags` or `argTypes.tags` does not trigger fallback.

If a story list changes after declaration, the plan keeps candidates from
its initializer and warns that later changes are unknown. A conditional plugin
list contributes stories from every branch. If a branch can omit the addon,
the plan also keeps tests matching the project's `include` or Vitest's default
patterns when no include is set. Other plugin calls such as `react()` can sit
beside the addon or replace it on a branch without causing a warning. The
planner warns about an unreadable imported plugin list in a branch or spread
when the import traces to the Storybook addon or the list appears beside a
visible `storybookTest()` call.
A plugin's `process.cwd()` refers to the planned command's working directory.
When Vite combines plugin arrays, a guaranteed addon in either array keeps
Storybook active. Storybook ignores MDX documentation. An ordinary Vitest
branch can still collect MDX tests through its own `include`.

If a story list is incomplete, the project's explicit `include` patterns supply
additional candidates. The plan recommends the full suite when a changed file,
deletion or entrypoint could affect a hidden story. A selected unit test with
no dependents keeps its targeted plan and the warning. If two Storybook
projects share a story, selecting it in one project does not cover the other
project's unreadable story list. Glob characters in the config
directory name match literally. The plan warns when imported or re-exported default
metadata, an unresolved spread or a computed key it cannot resolve could
hide a tag filter in a story or preview. A local object exported as
`default` is checked normally. If the JavaScript parser cannot read a
story, such as a Svelte or Vue component, the plan warns about a possible
filter only when the source mentions `tags`.

A Vitest project with `test.typecheck.enabled: true` runs type tests during
a plain run. Changing an exported type can therefore select a file such as
`count.test-d.ts` even when the runtime test patterns exclude it. Each suite
applies its own include and exclude patterns within the project. Project
policy exclusions apply to both suites. Inline projects inherit root type
checking by default in Vitest 5 and opt in with `extends: true` in Vitest 4.

A test path can be a pattern to a runner. For example, Node can interpret
`[id].test.js` as a glob and pass after running only `i.test.js`. Plans protect
literal paths and narrow ambiguous filters where the runner supports it.
Vitest matches substrings, so a filter for `auth.test.js` can also run
`oauth.test.js`. The `vitest-substring-filter` warning identifies an extra
match using the filter as printed, including when a working directory shortens it.
Bun uses an explicit path for collisions across projects sharing a config.
Playwright matches absolute paths, so even a filter anchored to `/auth.test.js`
at the end of a path can match `admin/auth.test.js`. The
`playwright-suffix-filter` warning names that extra match.

When an explicit `tests.playwright.projects.<name>` policy produces a
`--project <name>` target, the plan checks the target's own loaded Playwright
runner config — or every loaded Playwright runner config when the target names
none. If `<name>` is provably absent from the checked config(s) (including a
fully read config with no `projects` key), the plan emits one advisory
`playwright-project-missing` warning per missing project while keeping the
command unchanged. Partial or dynamic project lists (spreads, function calls,
environment conditions, or opaque names) and unread configs among the checked
config(s) emit no warning. The warning names the project, the runner config
file(s), and the fix (declare the project in the runner config, or remove or
rename the mapping). It never triggers full-suite fallback, never marks
dependency coverage incomplete, and never changes the exit code or fails
`--unresolved-config error`.

A Jest or Vitest configuration change can break tests without changing any
import, for example when the runner stops providing globals. The plan selects
tests that run with the changed configuration, even if it declares no setup
files. When a configuration lists project files, changes to the list and
changes to a listed file both reach the tests they affect. Changing just one
child leaves tests owned only by its siblings out of the selection. A Jest
configuration built with `Object.assign(...)` merges its arguments left to
right, follows CommonJS `require(...)` base configs, and selects owning tests
when those base configs or merged setup files change. Imported local factory
functions called with literal arguments are followed through `require`,
`import`, named or default exports, and one re-export, including in
`projects: [...]`. When the returned expression cannot be read, the owning tests
stay selected for changes to the factory or files named in the call and the plan
warns that the config is only partly read.

Jest's default transformer, `babel-jest`, can fail before a test imports any
application code. The plan tracks the Babel root config, package-relative
config and local modules they import for tests that use this transformer.
A preset or an explicit transform can change which tests use Babel.
The Jest project root, Babel's `rootMode` and `configFile`, and package
boundaries determine which configuration changes reach each test.

Local Babel presets, plugins and extended configs can also break a suite.
Plans follow their paths through chained configs, environment settings and
overrides. For function configs, the plan includes each readable return
branch without running the function. It warns when it cannot read Babel
options or a spread, since those may supply more inputs. Local transformer
re-exports and multiple factory calls can each contribute Babel inputs.
A local transformer that loads `babel-jest` depends on both the
transformer module and its Babel inputs. When a transform entry or spread
cannot be resolved, the plan keeps possible Babel users. Deleted configs and
removed manifest settings can still reach the tests that used them. Each
imported source or setup module uses its own matching transform and relative
Babel config. Inline Jest projects use their own transform defaults.

Jest and Vitest warn and keep both readable settings and default matches
when a statement before the return could change or expose a returned
setting. This includes access through an alias, a containing object or a
helper. If the planner cannot rule out that access, it falls back.
Logging a message, loading environment variables or building an unrelated
plugin list leaves the test settings exact. A readable Jest callback can
narrow the plan. The `jest-callback-scope` warning explains that change
without triggering a full-suite fallback.

When a callback can change a setup list or assigns its first setup field,
the owning project keeps a fallback. A Vitest setup module can load assets
such as stylesheets or Vue components, so any file in scope can trigger it.
Jest covers JavaScript, TypeScript, JSON, native modules and configured
`moduleFileExtensions`. If Jest computes that list or spreads another list
into it, any file in scope can trigger the fallback. With known extensions,
an unrelated README edit stays outside the Jest fallback.

Logging the list, loading environment variables or sharing a path utility
does not change the setup value. Both runners can read literal setup paths
written with `require.resolve` or `path.join(__dirname, ...)`.
Vitest retains its existing fallback for `path.resolve` setup entries.

When a Vitest include list has runtime entries, tests with unusual names
can still depend on the change. The planner also checks files in that project
that import Vitest or call a global test API, respecting exclusions. A readable
list keeps its exact scope.

An unreadable Vitest `exclude` or `includeSource` pattern still produces a
warning. A test selected only under a named project still warrants a full
run. A targeted run suffices when the same config runs every changed test
without a project filter and the graph rules out importers. A shared helper can also
affect an undiscovered test, so the plan keeps the full-suite recommendation
when a helper changes or the graph lacks evidence.

Jest can map many import names to different files with one pattern.
The planner applies captures to readable paths, including paths built from
the config directory, and expands imported TypeScript paths with the
ts-jest prefix. Resolving one package leaves unrelated packages alone.

When a replacement stays unknown, the planner follows imports matching its
key back to their tests. With unknown keys it considers unresolved imports,
excluding built-ins and declared dependencies. README and package manifest
edits do not trigger this fallback. A possible match has low confidence
and adds no speculative graph edge.

A wide plan recommends running the full suite when it selects more than
half of the scoped test files, regardless of suite size. Selecting one of
one or two of two files recommends the full suite. Selecting one of two
keeps the detailed list. Selecting three of five produces a recommendation
with the counts and threshold in `fallback_reason` and `fallback_triggered`
set to true. `--full-suite-threshold off` disables only this file threshold;
the report size limit still applies. `--format compact-json` emits opt-in
compact JSON v1 (`compactVersion: 1`) with repeated warning templates hoisted
into a top-level `messages` map keyed by warning `type`; default `--format json`
stays unchanged. Compact JSON output retains requested Markdown comments and
counts the compact payload toward the size limit. The commands restore hoisted warning
messages when reading a saved compact JSON plan. `tests comment` can also
summarize a compacted full-suite plan. Only `tests why`, `tests graph` and
`tests audit` require individual test details.

An empty `selected_tests` array with a full-suite recommendation means the runner should run the suite. Omitting paths and reasons keeps
the report small even when many dependencies reach the same tests. The planner still
collects edge and resource warnings for every selected path, including
paths from later changed files. Markdown and explain output keep the warnings
and the incomplete dependency coverage notice.

An empty named-framework plan includes an `unconfigured-test-runner` warning
when the requested runner is not configured, another runner is configured, and
planner discovery finds neither tests nor runner configuration it could
plan from. The warning's `file` names the missing `tests.<runner>` setting
(`tests.rust` for Cargo), and its message names the requested runner and the
configured runners. A plan stays quiet when the requested runner is configured,
when no runner is configured, when planner discovery is inconclusive or the
plan already falls back, or when discovery finds tests or runner configuration
even though the current change selects none. JSON output carries the warning in
`warnings`; paths and commands output print it to stderr because
those formats have no warning field.

A few selected tests can still produce a large report when many changes
reach each one. After the file threshold, the planner checks the requested
format, including the final newline. The report size limit defaults to
536,870,888 UTF-16 code units, the longest string Node can hold. A report
exactly at the limit stays intact. At the first unit over, counting stops
and the full-suite recommendation gives the minimum observed size and the
limit. The recommendation itself can exceed a small limit. Paths and
commands fail without printing a partial list.

A plan compacted by the full-suite file threshold or report-size limit keeps
warnings about unresolved Kotlin tasks and Cargo targets. Both kinds of
compaction omit `unaccounted_changed_files`. A selection that already exceeds
the file threshold skips unaccounted accounting, so such a plan can lack the
`runner-environment-unaccounted`, `typescript-config-unaccounted` and
`unaccounted-change` warnings produced by that step. Warnings produced while
analyzing the input, such as .NET copied-file warnings, remain after
file-threshold compaction. Report-size compaction removes all three warning
types. Determining which changes lack a matching test requires the reasons the
planner stopped collecting. A missing list on such a plan leaves that question
open. Use both `--full-suite-threshold off` and `--report-size-limit off` when
checking unaccounted changes.

A Django test can depend on a management command without importing its
implementation. Python plans and `dependents` follow an imported
`call_command("tally")` to `management/commands/tally.py` when a literal
`INSTALLED_APPS` list or tuple identifies one owner. With separate development
and production settings, each readable list contributes its own unique
owner. Both commands reach the caller if the owners differ. An unrelated
extra app leaves the selection unchanged.
Local re-exports through star imports and aliases of the management
module count, as does `call_command(command_name="tally")`.
The planner follows literal additions through `+=`, `append`, `extend` and
`insert`. An unreadable addition keeps the list uncertain even if later
additions are literal, so computed callers remain in scope.
For an entry such as `shop.apps.ShopConfig`, the class's literal `name`
identifies the app directory. An unmatched entry keeps computed callers in
scope, but a literal command with one matched owner still gets an edge.

In a package that calls `call_command`, an unreadable `INSTALLED_APPS`
produces a warning naming the settings file. A change to a possible command
owner, the settings file or their dependencies can require the suite.
An unrelated traced change still selects just its affected tests.

A computed name or unpacked argument can reach other commands in the same
package. Changing a possible command or changing or deleting a module it
imports, directly or indirectly, keeps the suite fallback even when a literal
caller is known. Unknown or duplicate owners add no dependency edge.

A changed launcher that configures Django settings and runs the test suite
can affect every test in its package. The plan names the launcher in its
fallback reason even when discovery also selects the launcher as a test.

In a Python plan, assigning a request URL to a variable preserves the
HTTP reason for selecting a test. For example, `url = "/health"` followed
by `requests.get(url)` can select the test when the health route changes.
A branch can supply more than one path or client base. A local client
on one arm can reach the route even when another arm uses an external host.
A request in `finally` can see a value from an interrupted `try` body.
A request after the block sees only values from paths that continue.
When the destination remains unknown, `python-http-unresolved` identifies the call for review.

A custom Vitest runner can fail a file after its assertions pass. A change to
the runner or a module it imports selects the tests in projects that use it.
Custom environments and snapshot environments work the same way because
they control test execution and snapshot comparisons. Vitest imports even
a runner named `default`. When a conditional spread could set one of these
modules, the plan warns and selects the owning project's tests unless a
later value settles the option. When `extends` is undecidable, changes to
root modules, setup files and global setup can select the project too.
An explicit `extends: false` keeps it independent.

Vitest 5 gives inline projects the parent setup files and aliases by
default. A change to a file behind a relative alias selects tests that
import it. Referenced configs can declare projects of their own, so the
plan uses the full project name, such as `pkg (unit)`. A local Vitest
dependency range that excludes version 5 and later keeps the earlier
project defaults. The planner also checks the installed runner, including
a hoisted copy. When the version is unknown it includes the newer
dependencies to avoid missing tests.

A Next.js proxy can affect every request. Global configuration fallback
recognizes a proxy with a compound suffix such as `proxy.page.js` when
the project's `pageExtensions` includes `page.js` and the file sits at
the project root or directly in its `src` directory. If the planner cannot
determine the extensions, it triggers fallback and names the config to check.

Vitest resolves a relative `test.dir` from the runner working directory. A
project that searches `unit` can keep Playwright specs beside it without
sending them to Vitest. Setup files and aliases still resolve from the
project root. An unresolved discovery directory triggers a fallback.

A Vitest plan keeps tests that reach a source module through a literal
`vi.importActual`, `jest.requireActual` or Node `createRequire` load. A
test that uses a regular import can no longer hide those readers by
providing the only trace to a changed module.

When a missing npm base leaves TypeScript resolution undecided, a change
to `shimmer.css.js` can still select tests through an import of `./shimmer.css`.
The same applies to a possible type-only JSON import. The plan follows these
candidates without a suite fallback. Ordinary dependency queries omit them.

A generic `deleted-file` warning records a deletion. A native plan reports
`untraced-deleted-file` when it cannot identify the tests that used a deleted
source, helper, manifest, lockfile or fixture. This uncertainty can remain
even when all tests run. Check that the selected tests cover the affected
packages, especially when a limit applies.

Changing a Playwright storage state file selects the projects that can read
it. The generic plan and impact report show a proven read as `resource`.
Possible reads and project-scoped Playwright selections use
`playwright-storage-state` so a shared spec can retain its affected projects.

When a Playwright matcher or test directory is uncertain, plans and impact
reports retain possible consumers of the config and resolved global hooks.
The low-confidence `playwright-setup` step records that uncertainty without
claiming a proven graph edge.

When a Playwright setup test changes, the plan also selects tests in projects
that depend on its project in the same config. A confirmed dependency uses
`playwright-project-dependency`. A possible dependency uses
`possible-playwright-project-dependency` at low confidence and adds no
graph edge. For example, a spread after `name: "seed"` can change the name
at runtime. Targeted triggers and commands keep the written runner label
`seed`, but the label alone cannot prove a dependency.

When a Playwright setup spec changes, `tests plan` without a framework and
`tests impact` keep possible consumers at low confidence if the prerequisite
name or dependency list cannot be read statically. The report warns with
`playwright-project-dependency-unresolved`. Projects without dependencies
stay out of this expansion.

A test source can supply inherited methods without providing its own
runnable test. Java, Kotlin and PHP plans keep identifiable abstract bases
and helpers in dependency paths and omit their standalone commands and
runnable counts. Changing a base can still select concrete descendants in
other packages. Spring annotations on a Java base and custom PHPUnit
suite layouts do not make an abstract class runnable. Java and Kotlin inspect the runner in
`@RunWith`, including explicit imports and Kotlin aliases. `Suite`, `Enclosed`
and `Categories` keep the abstract base as a suite entry point. Ordinary
runners such as SpringRunner, RobolectricTestRunner, Parameterized and
MockitoJUnitRunner select only concrete subclasses. Mockito's nested
`StrictStubs`, `Silent` and `Strict` follow the same rule. An unrelated
`Other.StrictStubs` stays unknown. Unknown runners and `JUnitPlatform`,
which can also launch suites, keep both the base and concrete subclasses. Discovery keeps
explicitly listed concrete tests and ambiguous files, including Java files
with multiple top-level classes and PHP files with Pest registrations.

Kotlin Multiplatform tests use the JVM task declared in the package's
`build.gradle.kts`. A default JVM target runs `jvmTest` and a target named
`desktop` runs `desktopTest`. A shared test needs a single identifiable JVM
target. If the task is uncertain, the report retains `test` and warns with
`kotlin-task-unresolved`. Conventional `src/test` keeps its existing command.

When MSBuild cannot evaluate a .NET project, or when a configured .NET project
is missing, unreadable or invalid, the report warns with the project path and
reason while preserving selections from readable projects. Without the .NET SDK,
a malformed imported MSBuild file such as `Directory.Build.props` is reported
once under its own path with the configured projects it affects. The warning
leaves test selection and fallback policy unchanged.

A test can read a Markdown page, and the page can link to a changed file. When
the page cannot be read, its links are unknown, so the plan selects every test
that depends on it and names the page in a warning.

A .NET plan made before `dotnet restore` still selects the tests of projects
that reference a recognized test package or enable a test runner themselves. A
project with several target frameworks gets its files from the project file.

A test file that is not UTF-8 is still selected when its own compiler accepts
it. When a source of the planned language cannot be read, the plan warns with
its path, because a test connected through that file can be missing. Vitest,
Playwright, Jest, Bun, Node, Swift, and .NET plans also warn when an unreadable
backend or queue source could connect a changed file to an unselected test.
When the plan cannot read the removed side of a possible queue worker, it
names the file and warns that tests that enqueue its jobs may be missing.
Jobs recovered from a partially parsed diff still select their tests; when a
partial fragment holds no worker registration, the live worker's jobs are
widened as for an unreadable old version. Regenerating the patch with
`git diff --text` and without `-D` provides readable text for files Git
treats as binary or elided deletions; if the warning remains, run the
affected enqueue tests separately.

A literal `Bun.file("data.txt")` read selects the consuming test when the file
changes. A page imported as a Bun route also depends on local module scripts
referenced by its HTML. Importing the same document as text only depends on
the HTML itself. Named imports of `file` and `serve` from `bun` work the same
way as the global APIs. Local script paths can carry a query or fragment.
Plans warn when a bundled page is unavailable because any of its scripts
could have changed. Dynamic file paths follow the same warning rules as
Node filesystem reads.

Configured Bun and Node projects use the same dependency graph. A shared
helper can select both runners, while a Bun preload affects the tests owned
by its configuration. The selected runner determines the command even when
a Bun test imports Vitest.

A change in a Go package's `testdata/` directory selects its tests even
when code computes the file name. This selection is a precaution. Only
literal reads add dependencies.

Detailed JavaScript runner plans warn when no selected test accounts for a
Prisma schema (`*.prisma`), a SQL file under a `migrations` directory, or a
change to `scripts.test` in `package.json` confirmed by comparing revisions.
Generated clients, database state and script environments can affect tests
without an import edge. The `unaccounted-change` warning names the file and
the runner's trigger setting. It leaves selection and fallback unchanged.

Outside migrations, a separately applied SQL file can change the database
before tests start. The same warning covers definitions of views, materialized
views, functions, triggers, types and tables. Either side of a change can
supply a definition. Replacing the last view with a query still warns when
the base revision or diff shows the removed view.

A query or seed change alone stays quiet, including with a unified diff and
no explicit head. The planner uses the checkout and the diff to inspect both
sides. It warns if the SQL cannot be parsed or no contents are available.
Paths and commands output send these SQL warnings to stderr.

Detailed Go, Python and Java plans warn about unaccounted non-source changes
when fallback for unaccounted changes is off. Detailed PHP plans give the same
`unaccounted-change` warning for non-PHP files under a configured app's
`tests/` directories, beside a discovered PHP test, or matched by the active
environment's `include` patterns. A dynamic read can escape detection outside
these locations. Symfony service containers and the YAML they import have
their own diagnostics. Other YAML follows the same rules as other test data.

Rails plans give the same warning for an
unaccounted `Gemfile.lock` or `.gemspec` change because a gem can expose a
different name to `require`. A plan whose selection already exceeds the file
threshold can lack it because unaccounted accounting is skipped; report-size
compaction removes it.

Rails can render a template and call its helpers without importing either in
the test. A change to any file under `app/views` or a Ruby file under
`app/helpers` therefore selects the owning app’s tests. This includes views
such as `index.html.haml` and `index.json.jbuilder`, even when a direct helper
test already matches.

With a baseline, Python and PHP plans trace package upgrades through the
same import graph as JavaScript lockfiles, including shared setup. Composer
provides PSR-4 and PSR-0 namespaces in either revision and traces class,
function, and constant imports (`use`, `use function`, `use const`, grouped
forms) as well as qualified function calls and constant reads. PSR-0 prefixes
match underscore-separated class names with or without a trailing `_` (for
example `Legacy_` matches `Legacy_Client` and `Ember` matches `Ember_Config`)
while staying separate from PSR-4 so PSR-4 prefixes never widen across `_`.
For uv and Poetry, distribution names are only a hint. A change to `quill-box`
selects tests that import `quill_box` or `quill.box` and their submodules. An
unrelated import name can still escape detection. Each package without a path
to a test gets a warning, even when another package in the lock selected
tests. Unmatched packages, missing baselines, and malformed revisions for these
lockfiles do not trigger `globalConfigFallback`; they remain unaccounted for
opt-in `unaccountedChangedFilesFallback`. Non-owning runners still emit
`unaccounted-change` for these lockfiles unless the owning runner is
configured and planned in the same request or the plan already warns for the
file.

JUnit Jupiter can run an extension before a test that never imports it.
If any module or test task under a configured Java root enables automatic
discovery, the plan warns when a registered provider or a file it directly
imports changes. Nested providers are matched to their enclosing source file.
This warning does not follow static imports. It names the service descriptor
and leaves test selection unchanged because the descriptor alone cannot
establish which test runtimes load the extension.

A Go command names the folder of its module, or the package's path from the root
when a `go.work` there lists the module. It then runs from the root as printed,
and two modules with the same package path keep a command each. The exception is
a module that an existing root `go.work` leaves out. Go refuses its tests, so the
plan has a warning that names the module. A `go.work` that cannot be read gets a
warning with the error. `tests targets go` prints the same commands, without
these warnings.

A design system often exports every component from one barrel file. When one of
them changes, a Vitest or Playwright plan selects the pages that import that
name, so a change to a dialog does not run the tests of every page with a
button. This includes a named read from `await import('./components')`.
The plan keeps tests that can observe a sibling's initialization or read
the whole namespace. It also keeps them when the names cannot be proved.

An explicit Playwright project can include specs outside its runner's
`testDir`. When a page changes, the plan also considers those specs' visits
and selectors using that project's base URL and test ID attribute.

A known Playwright match can establish which project owns a file. An
unresolved exclusion keeps broader selections in the plan.

A later spread can replace a Playwright profile and its entire project list.
An explicit profile after that spread restores a known selection.

Playwright and Vitest project factories can read a list from an object.
If the variable holding that object is reassigned, its initializer may describe
a different list from the one the factory returns. Treating the original list
as complete could skip tests. The planner can instead warn that the project
list is unresolved and fall back to a broader selection.

A named project factory can be recovered through one unambiguous `export *`.
A value-looking re-export of a name declared only by an erased TypeScript type
or interface does not shadow that star export. An ambient `declare global`
variable does not create a module-local runtime binding, so it does not shadow
the star export either. A runtime, merged, or unresolved local name still
shadows it; when that runtime factory cannot be read statically, the plan
remains incomplete instead of using the star candidate.

When a .NET project names a file in a literal or wildcard `None`, `Content`,
or `EmbeddedResource` item with `CopyToOutputDirectory` set to `Always`,
`PreserveNewest`, or `IfDifferent`, dependency planning selects the project’s
tests when that file changes. An explicit `EmbeddedResource Include` also
selects dependent tests without copy metadata because the assembly itself
contains the resource.

SDK projects also embed `**/*.resx` by default. The SDK can be declared
with a project attribute, an `Sdk` element or explicit SDK imports. This
includes satellite files such as `Strings.fr.resx` and files with only
`Update` metadata. A nested project's resource can belong to both projects.
Each project excludes its own `bin` and `obj` directories, hidden folders
and `DefaultItemExcludes` matches. Setting `EnableDefaultItems` or
`EnableDefaultEmbeddedResourceItems` to false disables the default glob.
An `EmbeddedResource Remove` takes matching items out in declaration order.
A removal in `Directory.Build.props` precedes the default glob, while one
in `Directory.Build.targets` follows it. A deleted resource
still selects dependent tests when the glob would have included it.

`Include` and `Update` paths can use MSBuild
`*`, `?`, and `**` wildcards. A linked item connects through its `Include`
source path, and an `Exclude` on that `Include` removes matching inputs.
A deletion still selects the copying project’s tests even when the deleted
file was the last match for a wildcard.
MSBuild expressions in those paths are not expanded. `tests plan dotnet`
without `--direct-test-owner` and `impacted-checks` emit the build input
warning (`unaccounted-change`). The declaration identifies the project but leaves
individual runtime readers unknown. A JSON file’s location alone does not
trigger this warning.

A .NET test file can belong to several projects. Editing the file runs every
owner. When only a referenced library changes, the plan runs the owners that
depend on that library, including through intermediate projects. Independent
changes can select different owners of the same file.

Without MSBuild, the planner collects top-level properties, including
properties reached through SDK imports, before it applies compile items, so
a later property group wins. A property assigned inside a `Target` does not
replace that evaluation-time value. Within each pass it still follows SDK
import order: `Directory.Build.props` before the project body and
`Directory.Build.targets` after it. Each of those imports uses the switch
value at that position. A property set in the project body cannot undo a
linked file already added by `Directory.Build.props`. A later settings
import can still enable `Directory.Build.targets`. If that import is
conditional, the planner keeps tests that could run in either configuration.

When MSBuild reports the active compilation symbols, the planner can rule
out inactive C# test aliases. A missing symbol may be added at build time.
An uncertain alias or source inclusion keeps
possible tests eligible. An unresolved compile include reports incomplete
analysis. A literal prefix that ends at a directory boundary keeps candidates
inside that directory only, so `linked/` does not include `linked-old/`. A
prefix that ends mid-component, such as `../linked/Suite`, still matches the
rest of that component. A known property value is expanded before semicolon
splitting, and an unknown property in the same list stays unresolved, so
later list entries stay candidates even when they resolve outside the
project directory. A skipped import drops property values and SDK import switches recorded
before it, because the unread file could have replaced them; a later
unconditional literal still applies. Widening for that skipped import happens at its
position among compile items, so an earlier removal does not drop a file the
unread import could restore. A wildcard before the expression keeps candidates
beneath its last static directory. An import that is missing, unreadable,
or past the visit cap reports the same incomplete-project warning with the
import path and reason. Malformed project or imported XML produces a warning
while complete earlier items can still identify linked tests, even inside an
unclosed item group. When malformed XML precedes the first completed item,
the recovered project root still allows inherited build files to add linked
tests.
A removal cannot rule out a test when the unreadable suffix may restore it.
A possible owner cannot replace a confirmed project when resolving helper
references. A literal conditional member likewise outranks a candidate added
only by widening an unresolved expression or malformed import. When SDK
defaults are known to apply, a file they include does not remain merely
speculative because that widening also named it. Project memberships preserved
for uncertainty still contribute their reference scopes when ownership ranking
chooses another project. Direct-owner .NET plans carry the same
incomplete-project warnings as grouped plans.

A Swift package consumer depends on every source in its declared dependency,
even when several targets share a directory. An Xcode app is a consumer of each
local package it links, so a change in the package also selects the tests of the
app. This holds when the project and the package are only side by side in one
workspace and the project file stores nothing but the product name.

SwiftPM bundles a declared resource for the entire target. Changing a file
named by a literal `.copy`, `.process` or `.embedInCode` path, including a
file inside a declared directory, selects tests through the owning target.
A target's `exclude` entries remove files and subdirectories from a
`.process` directory. SwiftPM copies a `.copy` directory whole, so exclusions
inside it do not remove individual files. An Xcode target likewise bundles
the files in its Resources build phase, including the contents of an asset
catalog. These rules also apply to tracked deletions named individually or in
a changed-file list. If one target alternative excludes a directory and another
excludes a file inside it, both leave that file out of the bundle.

A `Package.swift` is a program, and many packages build their targets with a
small helper function. The plan reads such calls, so these modules select their
tests like targets written out. Code that only a Swift run can answer, such as a
loop or a name from an environment value, gives a warning with its line instead.
Without the warning, a plan that misses a test target looks the same as a
complete one.

When Swift packages, Xcode containers, or Swift projects are configured, that
configured ownership is authoritative: unconfigured `.swift` files outside those
roots (such as unconfigured XcodeGen app tests) are skipped by filename fallback
rather than emitting a root `swift test --filter ...` command. Each such file
that changed directly (also kept in `unaccounted_changed_files`) or was omitted
during a fallback emits an `unconfigured-swift-test` warning naming
`tests.swift.packages`, `tests.swift.xcode`, and `tests.swift.projects`. A
candidate test file inside a complete SwiftPM package folder that belongs to no
target and is not excluded by that manifest (for example an unconfigured app
beneath a root package) is also skipped and emits `unconfigured-swift-test`
stating it belongs to no test target; non-test target sources and manifest
exclusions emit no warning, and nested packages are judged by the innermost
package folder. A `.swift` file under a test target's root that its explicit
`sources` list leaves out also emits `unconfigured-swift-test`, unless the
manifest or `tests.swift.projects` excludes it. Packages with a target whose
`path` had to be guessed because it is computed emit no
`unconfigured-swift-test` warning, while test selection stays unchanged and
adjacent unconfigured apps or nested packages with known roots still warn.
Incomplete configured roots retain filename fallback only inside their own
folder: SwiftPM packages with missing or unparseable manifests,
unresolved test target roots, or manifest gaps (excluding complete nested
SwiftPM packages), and Xcode projects or workspaces with missing or malformed
manifests or unreadable test-target members or groups. When Swift facts are
unavailable, filename fallback remains active.

Swift and .NET plans use the classes declared in each selected file to
limit the runner command. Swift Testing selects suites by type and top-level
tests by function name. A parameterized test runs all its cases.
A file with two XCTest classes selects both,
even if neither name ends in `Tests`. A qualified extension selects its
owner. In SwiftPM, a final subclass with its own tests can use a class
filter when the same test target defines its base as a direct subclass of
`XCTestCase`. The filter includes inherited tests on that subclass. Changing
the shared base keeps the whole target because several classes can run its tests.

VSTest matches class names by substring, so similar names can also run.
A sealed .NET class with its own test methods can use a class filter even
when it is partial. The planner keeps the whole project when another class
could run inherited tests, as with an unsealed partial or derived class.
Other reasons to keep a whole target or project include aliased XCTest
owners, NUnit namespace setup and VSTest filters over 16 KiB. The plan
explains why it kept the wider command. The filter budget leaves room for the rest
of the Windows command line and is independent for each linked project
target, so one oversized project does not widen another target's filter.

A .NET class that the filter leaves out does not run, so the plan counts
attributes that may mark a test: the built-in ones, classes that extend them in
the project itself or in one it references, and, in test projects, package
attributes named like a test such as `[SkippableFact]`. Elsewhere a name alone is
not enough, and a name declared in an unrelated project does not count, which
keeps production code from being read as a test and gaining dependencies.
Reqnroll and SpecFlow generate their test classes from `.feature` files, so
those files count as tests of their test project, which runs whole. Where the
step definitions live in another project, a change to the project or to one it
references selects it, because a scenario names no class or method to follow.
That includes its packages: a version bump reaches the project even when it
holds no `.cs` file.

Swift plans keep helper files in the dependency paths and mark them as
support. A static factory such as
`static func testInput() -> String` is a helper. An instance method such as
`func testParsing() throws` can run through XCTest even when the base class
is declared elsewhere. A method returning `Int` can also run when a SwiftPM
dependency provides an inherited alias for `Void`. An explicit `Swift.Int`
return still identifies a value-returning helper.

A plan that leaves out a spec because the Playwright `baseURL` cannot be read
names that spec, also when a page object, fixture or helper opens the page. The
[same evidence](playwright-check.md#settings-that-cannot-be-read) as in
`playwright check` keeps specs that check another site out of the warning.

Changing only `next.config.ts` selects Playwright specs that follow a local
redirect or rewrite, including routes with captured path parameters. The
coverage reason has `via: ["route"]`. A direct visit also depends on the config
when it needs the app’s `basePath`, such as `/market/fruit/42` for a page at
`/fruit/42` mounted under `/market`. Without a mount, a direct visit to the
destination has no dependency on the alias. A static page takes precedence
over an array rewrite.
Registered integration tests link to the canonical page they exercise, even
when a browser would follow a redirect at that path.

Playwright plans follow navigation through the page objects, fixtures, helpers and
route constants a spec uses. A changed page or layout therefore selects the spec
even when the spec file itself holds no URL. So does a diff that removes a route
literal, because a spec that still opens the old route is about to fail. A
navigation whose URL is not readable, or a page object that does not parse, is
reported when it can be the reason a spec is missing, so an incomplete plan does
not look complete. See [route-test edges](../graph-edges.md#examples-and-counterexamples).

When one spec reaches 4,096 distinct functions during navigation analysis,
the plan keeps that spec and names it in a `playwright-navigation-unresolved`
warning. This includes module initializers and separate copies of methods
on different instances. The limit prevents one spec from exhausting the
analysis while other specs still receive their own budgets. The limit alone
adds no reason linking the spec to a changed file. An otherwise unaccounted
change can still trigger full-suite fallback.

`playwright-test-flow` also reads `tests.playwright.navigationHelpers`.
It follows readable implementations first. Otherwise a declared call counts
as one navigation on its single tracked page. Missing evidence of confirmation
or interaction leaves the flow incomplete.

For helpers listed in `tests.playwright.navigationHelpers`, the plan reads
the URL at the call site even if the helper delegates to an npm package.
For example, `navigateTo(page, path)` selects the spec when `path` is a
constant, a loop value or a template that points to a changed page. If the
URL cannot be read and the spec could be missing from the plan, the plan
reports `playwright-navigation-unresolved` at the call. Repeated gaps for
the same configured helper share one warning. Its file and line identify
the first call and its message lists every affected location.

An explicit destination index lets the planner distinguish a URL from
an opaque page or label. For example, with `visit[1]`, the call
`visit(makePage(), "/settings")` links the spec to settings without a
warning. With `visit[0]`, a runtime first argument still warrants a warning
even when a later argument looks like a URL.

Playwright planning exits with code 2 when a project depends on a `testDir`
accessor or a dynamic value that discovery cannot resolve. Even a run-all
plan needs a directory to assign tests to the right project.

Cargo planning (`tests plan cargo`) narrows workspace test runs inside large
crates without splitting crate architecture. Because changing one library
module or fixture file rarely exercises unrelated integration suites, the
planner follows `Cargo.toml` workspace dependencies, `mod`/`use`/`include!`
trees, and static fixture paths to select only affected test targets and test
modules, merging module filters per target command and failing closed to
unfiltered crate or workspace runs whenever static soundness breaks (macros,
build scripts, manifests, unparseable files, or unmatched fixtures).

A library change can break examples in its documentation or in a dependent
library. Cargo plans select a doctest target for each affected library with
Rust examples, including examples from Markdown loaded by a literal
`#[doc = include_str!(...)]`. Each target names the library root and runs with
`cargo test --doc`, even when Nextest runs the other tests. It is an additional
target on the root's file-keyed `selected_tests` entry, while
`execution_targets` still has a separate doctest command. Libraries with
`doctest = false` have no such target. A computed doc path produces a warning
because the planner cannot tell which edits affect that documentation. When
workspace feature unification activates non-default features for the package,
the doctest command passes them so examples behind those gates still run.
Doctest selection is added after file limits and grouping, so `--limit-files`
does not bound the number of affected libraries whose documentation is
selected, and a doctest addition is not reported separately in `groups` or
truncation.

A source file's own inline tests say nothing about the tests of its users, and
in a package with integration tests neither do its other unit tests. Integration
tests that run a binary name no source file, so a file the binary uses needs
them. A re-export decides which item a name means, so changing it selects the
tests that use that name, though they say nothing about the rest of the file.

Go plans follow the same idea. `go test` compiles a package together with its own
tests, so finding those says nothing about a test in another folder that starts
the program with `go run` or as a built binary. When a program uses the changed
file and the plan found only tests of the file's own package or of a program,
it keeps them and adds the tests of the whole module, and of the program's
module when that is another one and has tests. A library that no program uses stays narrow.

Changing or deleting a file embedded with `//go:embed` changes the compiled
Go package. Its own tests and tests that import it can both run. If a program
uses the package, the same module fallback applies as for the embedding source.
An embed in a test changes only that test. Deleting a runtime input also selects
the Go tests that read it.

One test of a third package is enough to keep a Go plan narrow, even when it
uses only an unexported function there. For example, `cmd/server` imports
`internal/service`, which imports `internal/store`. A change to `store` then
selects the test of `service`, and not the end-to-end test that starts the
program. Widening here too would run the whole module for almost every change in
a service.

An unchanged file that Cargo cannot judge statically still widens a plan, because
a file read is not limited by Cargo dependencies. The plan names that file, the
condition and, where one place is at fault, the line, so the cause of a wide
selection can be found. A file that several packages compile counts for each of
them.

Cargo test and nextest skip benchmarks unless they opt into testing with
`test = true`. A change confined to such a benchmark, including its private
modules and `include!` fragments, stays in the plan with a `cargo-bench-skipped`
warning. Even an opaque macro or file read in that benchmark does not widen
the test selection.

A test, library, binary, example or build script can also compile or read a
benchmark file. For example, `include_str!("benches/template.rs")` in `build.rs`
makes the template a build input. These files keep their usual selection and
fallback behavior, including when a reference survives deletion. Configurations
that run all targets and workspaces with an unreadable manifest also keep
their existing behavior.

When a test, test helper, library or binary cannot be parsed, nobody can tell
whether it reads the benchmark. Benchmark files then stay in scope until that
file parses again.

A workspace can list only some of its packages in `tests.rust.packages`. A file
that Cargo cannot judge in an unlisted package, changed or not, counts for the
listed packages that depend on it. With no listed dependent it adds nothing
unless the planner selects the whole configured suite. Apart from an untraced
fixture, a file does not use this unlisted-package fallback only when a test
target or a `#[cfg(test)]` module positively reaches it and no product target
or build script statically reads or embeds it. An incomplete build script
disables this exception if there is a dependency override or if its package
or any transitive dependent is listed in `tests.rust.packages` or has a
binary. An empty package list puts every package in scope. A file missing
from the product module tree still needs positive evidence of test use.
For example, a `.rs` file that no target or module declares still uses the
fallback.

In an unlisted package, a changed file under `test-cases/` or `fixtures/` selects
the whole configured suite if no test traces it, regardless of its extension.
A deleted `.rs` file that no test traces also selects the whole suite.

Even when Cargo can judge a changed `.rs` file in an unlisted package, the
planner selects the whole suite if a dependency override can hide dependents
or if the package or any of its dependents has a binary. A test can start
that binary without declaring a dependency. The positive test-only exception
above is the only exception to this binary widening. For other files Cargo
cannot judge, a dependency override or an untraced fixture selects the suite
even if the file did not change.

Cargo’s default test harness matches substrings. A filter for `first::`
can also run `other::the_first::case`. When module names overlap in one
target and the selected file has a complete list of ordinary tests, the
plan names the tests exactly. It keeps a broader filter when the complete
command would exceed the Windows command-line budget or when raw identifiers,
conditional paths, conditional test attributes, or opaque macros prevent
complete enumeration. The Rust compiler can normalize Unicode identifiers, so
Cargo keeps the module filter for non-ASCII test names and runs the full target
for a non-ASCII module path. Nextest anchors a proven module path at the start
of the test name and preserves the full nested path when conditional attributes
only set lints. Both runners use a whole-target command when the merged module
filters would push the rendered command over 8,000 UTF-16 code units.

A workspace member can enable another member's integration tests or unit
test modules. For example, a benchmark crate that requests `serde` from a
library makes the library's serialization tests part of the workspace run.
The plan passes the extra features to the selected package so running its
command alone exercises those tests. A direct change confined to a disabled
target or module gets a warning naming the missing feature.

Default features can make a test or binary runnable indirectly. If the
default feature enables `formats` and `formats` forwards `image/png`, Cargo
also enables the optional `image` dependency. A target requiring its implicit
`image` feature belongs in the plan. Weak forwarding such as `weak?/png`
leaves an otherwise inactive dependency disabled. Missing this distinction
can skip a runnable test or schedule one that Cargo refuses to run.
If a target gate depends on a platform-specific dependency, the plan keeps
the package and lets Cargo select runnable targets for the build platform.
A scope limited to an unconditional sibling keeps its named selector.

Standard printing, writing and panic macros can contain calls and fixture
reads. Cargo follows their arguments, including the single payload expression
that `panic!` accepted before Rust 2021. An empty `println!()` adds no
dependencies. A shadowed name, incomplete argument parse or unknown nested
macro still widens the plan because the expansion may read other files.
A write can also call a user-defined `write_fmt` or a lower-level writer.
Formatting a value can invoke its `Display` or `Debug` implementation.
When a workspace package in reach defines a matching method, the planner
keeps possible readers because argument syntax alone cannot prove the
receiver type.

An exact reference explains why one test needs to run. It cannot rule out
another reader whose macro arguments or fixture path the planner could
not resolve. Those readers keep their package in the plan without a module
filter, even when an exact reference points to the same changed file.
An item macro can generate a test even when the file has no visible test
function. A filter for a single inline test module is safe only when it
covers all the tests the file can contribute. Otherwise the planner
keeps the enclosing module or the whole target.

A local Cargo patch can make a package depend on workspace code even when
its dependency declaration only names a version. The planner keeps those
consumers in scope when a build script or exported macro changes. It also
includes examples and benchmarks that opt into testing. An opaque source
include can hide a test, so an exact reference from another test does not
rule out running the including target.

A deleted Cargo file tracked in Git selects its fallback scope whether reported
by a diff or passed with `--changed-file` (or Node `changedFiles`). Deleting a
library source file (including under `fixtures/` or `test-cases/`) includes
downstream workspace crates, while deleting a file under a package's `tests/`
directory stays scoped to that package. Deleting a file still referenced by
`include_str!`, `include_bytes!`, `include!`, or manifest-relative fixture
paths selects every package that compiles a referencing source (and its
dependents when read outside `tests/`, bounded for unlisted crates by configured
dependents, dependency overrides, and workspace binaries) alongside any fixture
or rebuild fallback.

A package's real build script (`build.rs` or `package.build`) also selects that
package and its dependents when any statically resolved module, `include!`
fragment, or resource it reads changes, including inputs owned by another
package. When another package's library file is also mounted by a build script,
the ordinary graph keeps that file's library owner and module tracing intact
and adds the reading package and its dependents on top. Nested `build.rs` files
used only by ordinary targets trace normally. Incomplete or unreadable build
script trees retain dependents for changes in that package.

When a Vitest or Bun plan leaves a root `.env`, `.env.local`, `.env.test`, or
`.env.test.local` file in `unaccounted_changed_files`, it emits a
`runner-environment-unaccounted` warning because the runner can load that file
before tests start. The warning is omitted when fallback for unaccounted
changes is enabled, `--direct-test-owner` is set, the plan is a compacted
full-suite recommendation, or a test accounts for the file.

JavaScript, TypeScript, and all-framework plans emit
`typescript-config-unaccounted` when no test accounts for a compiler config.
Compiler options can change emitted code and module resolution. The warning
covers catalog entries, including inherited files such as `tsconfig.base`, as
well as existing files named `tsconfig.json`, `jsconfig.json`,
`tsconfig.*.json`, and `jsconfig.*.json` (for example `tsconfig.spec.json`
referenced by `ts-jest`). A compacted full-suite recommendation, fallback for
unaccounted changes and `--direct-test-owner` suppress it.

For deletions outside the catalog, the planner recognizes the same compiler
config names. For other `.json` files, the diff or base revision must show a
`compilerOptions`, `typeAcquisition`, or `watchOptions` object, or a nonempty
`references` array whose entries all have a string `path`. A deleted
`shared.json` containing only `extends`, `files`, `include`, or `exclude`
therefore goes undetected. The planner skips paths confirmed absent from the
base revision.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-plan.md)
