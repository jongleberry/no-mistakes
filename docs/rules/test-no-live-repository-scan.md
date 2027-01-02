<!-- cspell:ignore proptest Getwd -->
# `test-no-live-repository-scan`

<!-- cspell:ignore fdir realpath subshells -->

Rejects directory enumeration of the live repository that a Vitest or Bun test runs.
A test that lists `.github/workflows` at module load and then reads and parses
every file it found checks the repository, not the code under test. The result
changes whenever an unrelated file is added, and the work repeats on every test
run.

## Why and when

Use this rule when tests read policy from the repository itself (workflow
policy, lint-config shape, file-layout invariants). Run that check once in a
dedicated static CI command and keep the test for bounded fixtures that
exercise the evaluator. The rule does not ban filesystem access: reading a
fixture, or a directory the test created, is fine.

A test can enumerate shipped runtime assets when every possible scan path
resolves inside a declared tree. For example, a loop over the existing
`local` and `archived` directories under a module-anchored `assets/migrations`
can read both when that tree is declared. Adding a sibling outside the tree
or a missing directory keeps the finding because containment is unproven.

## Bun mock timing

A static import runs the imported module before the test file registers
`mock.module`. For example, if the module calls `readdirSync(process.cwd())`
at the top level, the rule still reports that call. If only its exported
`scan` function reads the directory, a replacement such as
`mock.module("./scan", () => ({ scan: () => [] }))` prevents a later
`test("scan", () => scan())` from reaching the original body. A Bun preload
can register the replacement before the test imports the module. Calls made
by the preload before registration still reach the original function, including
calls made while the preload’s static imports initialize.
A preload that imports the module and then replaces only `count` leaves
`scan` callable. A literal `scan: () => Promise.resolve([])` replaces the
scanner even though its body makes a call. A getter that returns the original
scanner does not prove a replacement.
The same timing applies when an imported helper calls `scan()`. If the test
calls that helper both before and after registration, the first call still
reaches the original body. If uncertain registration order or a replacement
could change which scans run, the rule uses the configured `unanalyzable`
policy for that uncertainty. It still reports independent scans. For example,
an unclear mock of a logger that never scans the repository leaves a direct
`readdirSync(process.cwd())` finding unchanged. A selected Bun test that
fails to read or parse makes the check incomplete.

## What it catches

Starting from the configured roots (Vitest projects and Bun tests that import
`bun:test` by default), the rule
follows the canonical call graph: the root files' own calls, their module scope,
every function they reach, and the module scope of every module they import.
At each reached call it reports a directory enumeration whose root is not
bounded:

- `readdir`, `readdirSync`, `opendir`, `opendirSync`, `glob`, and `globSync` from
  `fs`, `fs/promises` (with or without the `node:` prefix), and `fs-extra`, including
  `fs.promises.readdir`. The Promise API exposes `glob`, `opendir` and `readdir`
  directly on `fs/promises` and under `fs.promises`. There is no additional
  `promises` namespace on `fs/promises`.
- Any call into the glob packages `glob`, `fast-glob`, `tinyglobby`, and
  `globby`, other than their pattern helpers (`escapePath`, `isDynamicPattern`,
  and similar).
- Renamed imports (`import { readdirSync as ls }`), default imports, namespace
  imports, an imported helper module, and a wrapper around that helper all
  resolve through the same graph, so the finding is reported at the enumeration
  call wherever it lives.
- Direct `import.meta.glob` and `import.meta.globEager` calls, including static
  bracket access such as `import.meta["glob"]`. A `cwd` option does
  not relocate patterns or establish an owned root.
  Dynamic patterns and pattern arrays produce an unresolved-root
  advisory when their boundedness cannot be established.

A temporary directory can still lead back to the checkout. For example,
after `symlinkSync(process.cwd(), join(root, "checkout"), "dir")`, a recursive
`fast-glob` scan of `root` can enumerate the repository. The rule tracks
Node symlink writes to the same temporary allocation. Separate calls to
a helper that creates a directory each time have distinct roots. A helper
that returns a captured directory keeps its existing links, and links made
inside a factory remain visible to the caller. A separate clean
directory and a recursive wildcard scan with `followSymbolicLinks: false`
stay eligible. A fixed prefix such as `checkout/*.json` opens the link
directly. A Node lookup of `checkout` alone returns the entry without
enumerating it. Basename matching can turn `*.json` into a recursive scan
with `baseNameMatch` in fast-glob or `matchBase` in glob. An explicit
`./*.json` keeps its directory scope in glob. A separator-free literal
such as `fixtures` also loses its fixed fixture boundary when `matchBase`
is enabled because glob then searches descendant basenames. Put the
boundary in the pattern or working directory instead, for example
`globSync("fixtures/*.json", { cwd: process.cwd() })` or
`globSync("*.json", { cwd: join(import.meta.dirname, "fixtures") })`.
A missing or statically falsy `matchBase`, including `false` and
`undefined`, is disabled.
A dynamic value or an unproven spread is treated as possibly enabled;
a later explicit `matchBase: false` still wins over that spread.
Fast-glob and globby can still descend below the fixed base of a wildcard pattern with
`baseNameMatch` enabled. Globby also searches for `gitignore` or
`ignoreFiles` inputs separately and can follow links during that search
even when the result scan disables symlink following. Globby 14 and
16.2 differ on depth and link following during discovery. When only one
would enter the link, the rule reports an unresolved scan. A separate
live pattern still produces a finding. Both `live/**` and `./live/**`
can prune a directory. Globby expands `live/` for result scans by default,
while its ignore-file search receives the original exclusion. Tinyglobby can read a matching
directory even when `expandDirectories: false` prevents returning its
children. Its crawl root can itself be a symlink. Array patterns share
one crawl root. The depth limit applies from the working directory, and
ignored or hidden child directories can be skipped before descent.
An absolute temporary path needs a known working directory before a
depth limit can rule out traversal. A wildcard exclusion does not prove
that a hidden parent was skipped when dot matching is disabled.

Node's callback form `fs.glob("fixtures/*.json", callback)` has no options
when the second argument is a known function. A callback does not make
`fs.glob("src/*.json", callback)` safe or change how `globSync` handles options.

A glob must enter a configured fixture directory before its first wildcard
to qualify for the fixture exemption. For example, `crates/**/fixtures/*.json`
walks the live tree. Use `crates/sample/fixtures/**/*.json` to limit the walk.
This boundary also applies when a helper parameter or environment variable
supplies the pattern. Character classes and brace expansions cannot prove
a fixture boundary, even after a fixture component. Directory reads and
glob working directories treat wildcard characters literally.

A glob helper can use `cwd: join(root, "nested")` when each caller supplies
an owned directory and a bounded relative pattern. A dynamic child, parent
escape, or absolute pattern still needs review.

A sibling export can still have known callers when another test reads
`helpers.label`, `helpers["label"]`, or a default literal. A direct Vitest spy on a receiver-safe
sibling function selects only that function. A spy on the scanner, a dynamic
key or an escaped namespace still leaves its callers uncertain. A literal
fixture path passed to a named helper can establish a bounded read. A
`for…of` loop evaluates the iterable once, so it can read a fresh URL before
entering the loop. Passing the whole namespace or invoking a receiver-dependent method keeps the conservative check.

Only module directories below the analysis root contribute glob syntax.
A forwarded default uses the directory where the default was defined.
The diagnostic names the component that can match siblings. In
`tests/[id]/case.test.ts`, the brackets in `join(__dirname, "fixtures", "*.json")`
can match a sibling directory. Use `globSync("*.json", { cwd: join(__dirname, "fixtures") })`
to keep the directory literal.

A helper that passes its parameter directly to a Node glob without options
can accept a relative fixture pattern from every known caller. A native
`join("scratch", "..", "fixtures", "*.json")` normalizes to `fixtures/*.json`.
Raw parent steps and patterns that leave the fixture directory still report.

For Node, `glob`, and `fast-glob`, a helper can forward an owned base unchanged
or extend it with native `join` or `resolve`. For example, when every caller
supplies an owned temporary directory, `path.resolve(base, "*.json")` and
`join(base, NAME)` with `const NAME = "data"` stay bounded. The same proof
applies to `join(base!, "*.json")`, an immutable alias of the result,
and an options property such as `scan({ pattern: join(base, "*.json") })`.

Each suffix must be a known relative string. A runtime child such as
`join(base, process.argv[2], "*.json")` can redirect the scan. Use a fixed
child and avoid braces, character classes, parent steps and other unsupported
glob syntax. An unproven suffix produces an advisory that can fail a run
under `baselineRatchet`.

A directory URL can anchor a second URL. For example, with
`const base = new URL("./data/", import.meta.url)`, the path
`new URL("fixtures/", base)` stays under a fixture directory while
`new URL("records/", base)` reads a live tree. This distinction requires a
trailing slash and a base used only by native URL constructors. Even a
`const` URL can change through an alias.

An imported helper can create a temporary directory for a test. The helper
must return its own unchanged `mkdtempSync` string. Recording that string for
cleanup preserves ownership. A conditional return or a mutable buffer leaves
the caller's root unproven.

A CommonJS scan with a runtime path still needs a verdict at the call.
When every enumeration through a filesystem binding has its own verdict,
a second warning on the load would describe the same uncertainty twice.

A local function named `dirname` cannot prove a fixture boundary. A native
`node:path` join can establish a literal fixture suffix for a directory read,
including a join imported with CommonJS. A stable module directory or fixture
root can also anchor a template with a fixed child. Resolving symlinks
can redirect a path outside that lexical boundary. For example,
`join(realpathSync("assets"), "fixtures/*.json")` keeps a fixture-looking
suffix but reports a live scan because the resolved base may point anywhere.
Anchor the complete path lexically, such as
`join(import.meta.dirname, "fixtures", "*.json")`, or scan under an owned
temporary root. Environment assignments must retain the complete fixture
path because omitted parent steps can leave the fixture tree.

The built-in matcher does not cover `fdir` builder chains. Subprocess commands
such as `git ls-files` stay outside this rule unless `analyzers` names them;
use a dedicated static CI check for the rest. `enumerators` can add ordinary imported
enumeration functions, but does not interpret subprocess command arguments or
arbitrary builder chains. Opt-in `analyzers` entries name commands a test must
not launch against the live working directory; see
[Analyzer subprocesses](../../plugins/no-mistakes/skills/no-mistakes/references/rules/test-no-live-repository-scan.md#analyzer-subprocesses). Aliases of `import.meta.glob`
are also outside the direct-call matcher; keep the API call direct so this
rule can inspect it.

The enumeration is the trigger, not the later `readFileSync`: a scan that is
never read is still a scan, and every file it yields is covered by the finding
on the enumeration. A `readFileSync` of a fixed literal path is not reported.

The rule reports `import.meta.glob("/fixtures/*.txt")` as a live scan
because Vite’s project root can differ from the analysis root. A bare
pattern such as `"assets/*.txt"` remains unresolved even with an
importer-relative `base`. See the [runtime asset guidance](../../plugins/no-mistakes/skills/no-mistakes/references/rules/test-no-live-repository-scan.md#runtime-assets).

The rule recognizes `readdir` from `node:fs/promises` and `promises.readdir`
from `node:fs`. The dedicated promises module has no nested `promises` export.
A configured enumerator such as `cpSync` from `node:fs` keeps its finding even
inside a declared runtime asset tree. Its second argument is a destination,
so the rule cannot use directory-read options to prove flat traversal.

### New advisories for forwarded globs

A helper can receive a safe temporary directory and still scan outside it.
The rule now reports a forwarded pattern when a runtime child can redirect
the scan or a suffix such as `{../src,ok}` can escape the directory. The
advisory points to the helper's `globSync` call and identifies the caller.

In the saved `test-cases/rules/test-no-live-repository-scan/boundaries` case,
the following output lists the sorted advisory lines in `tests/suffix.test.ts`.
Line 23 receives the runtime child. Lines 24 and 25 receive the unsafe suffix
through an object property and a local alias. The spread on line 40 already
reported.

```text
Before  [40]
After   [23,24,25,40]
```

## Valid example

```ts
// tests/policy.test.ts
import { mkdtempSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const root = mkdtempSync(join(tmpdir(), "policy-"));
writeFileSync(join(root, "ci.yml"), "name: ci\n");
const names = readdirSync(root);
const bounded = readdirSync(join(import.meta.dirname, "fixtures", "workflows"));
```

Argument forwarding preserves each known position and property. Literal array
spreads and a helper's rest parameter can carry an owned root to an enumerator.
For object spreads, the last property wins: `{ ...inputs, outputRoot: root }`
retains the explicit owned root, while `{ outputRoot: root, ...inputs }` stays
unresolved when `inputs` is unknown. Object rest destructuring proves excluded
keys: in `main({ outputRoot, ...inputs })`, spreading `inputs` after the explicit
`outputRoot` cannot replace it. A real override or an opaque spread retains the
finding. Writes to a rest slot are followed in source
order. A conditional write retains the unchanged input alternative when the
enumerator is still reachable without that write. A slot write after an
enumeration in the same loop keeps the root unresolved because
the next iteration can read that write. Pass an owned root directly at the
enumeration to avoid relying on mutable forwarded arguments across iterations.

A destructuring default applies only when a caller demonstrably omits that
property. A whole-parameter default other than `{}` is not used to prove a
destructured property default, and forwarding an object parameter with its own
default keeps the property unresolved. Pass an explicit owned property to make
that input provable. Passing an explicit owned `schemaDir` proves
`function main({ schemaDir = process.cwd() } = {})`; omitting it retains the live
default. An unknown object or an explicitly unknown property is unresolved.
A fallback on a parameter property, such as `paths.schemaDir ?? DEFAULT`, is
checked against each reachable test caller. An explicit owned property supplies
the root for that call; a missing, nullish, live, or unknown property cannot
inherit that proof. Production call paths that the selected tests never execute
do not supply additional arguments to that proof.

Missing bounded argument facts do not establish omission: defaults require a
known argument count or a known missing property on a closed object.
Fallbacks that cannot be selected from proven caller properties retain every
finite alternative, including optional-chain and `||` fallbacks. Each reachable
alternative must be owned, a fixture path, or a known relative suffix resolved
under an owned base. For `resolve(worktreeRoot, project.root ??
project.test?.root ?? '.')`, the base and suffix are proved independently from
the same selected test callers. Closed literal objects establish missing nested
properties; unknown objects do not. Nested literal initializers are followed only
while their containers stay in property-read chains. Nested writes, mutating
method calls, and container escapes through aliases or call arguments keep the
root unresolved. The same restriction applies when an intermediate helper
forwards an object parameter: writes to the requested member or its parents,
and escapes of its containers, invalidate the caller's field proof. Unrelated
property writes and reads of the path string preserve it. Passing the path value
to other code preserves this proof only for a known immutable string. URLs and
buffer-valued filesystem results may be mutated through that reference; convert
a URL with `fileURLToPath` or keep the mutable value unexposed before scanning.
The default string-returning temporary-directory overload retains the string
proof. Literal property keys containing dots are not interpreted as nested
selectors. Absolute, unknown, and climbing suffixes keep the finding. Rewrite
them to literal relative paths or pass an owned root explicitly.
A parent lookup can use a file path supplied by the test, such as
`listParent(join(root, "notes.txt"))` followed by `readdir(dirname(file))`.
Use Node's native `dirname`, including a direct member call on an unmodified
Node path import. Every direct caller must supply a known child of an owned
temporary root. A root assigned in `beforeEach` can supply that child.
For `glob(pattern, { cwd })` or `glob([pattern], { cwd })` with caller-supplied
arguments, pass an owned `cwd` and a simple relative pattern such as
`**/*.txt` from every reachable caller.
For array patterns, pass a fixed `cwd` or a single parameter that already holds
the working directory. In `{ ...options, cwd }`, the explicit parameter wins
even when the spread might supply its own directory. In `{ cwd, ...options }`,
an unknown spread can override the directory, so the advisory remains.
A relative suffix that climbs above the owned directory, or `dirname` of the
owned directory itself, does not remain owned. Accessor-bearing objects and
object literals that set `__proto__` remain opaque to property/default proofs.

A zero-argument function can save `process.env.NAME`, `Bun.env.NAME` (or `env`
imported from `"bun"`), or the result of Node's
`tmpdir()` in its first statement and enumerate the value in that same function.
Use a single variable declaration and a named or namespace import for `tmpdir()`.
A native `join(tmpdir(), "logs")` can select a fixed child directory.
Every proven test entry must establish the owned directory before invoking the
function. Direct assignments such as `process.env.TMPDIR = root` or
`Bun.env.TMPDIR = root` count as
writes. For `os.tmpdir()`, assign `TMPDIR` on POSIX and `TEMP` on Windows.

## Static rewrites for mocks and cleanup

For a delegating `readdir` mock, give the original enumerator an explicit owned
first argument. Destructure the incoming path and options, reject paths the mock
didn't expect, and call `original(replicaRoot, options)`. A rest array can
carry an unmodified incoming path to the enumerator on some branches.

For session cleanup, save the session directory when setup creates it from an
owned `mkdtemp` root. Enumerate that saved path in `afterEach`, with a guard
if creation can fail. Read the saved path directly instead of recomputing it
from `os.tmpdir()` and a mutable session ID after a `vi.stubEnv("TMPDIR", …)`.

## Counterexample

```ts
// tests/policy.test.ts
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const workflows = join(import.meta.dirname, "..", ".github", "workflows");
const entries = readdirSync(workflows).map((name) => readFileSync(join(workflows, name), "utf8"));
```

Reported at the `readdirSync` call: it enumerates a path under the test
module's directory and a Bun or Vitest root reaches it.

A temporary directory can still expose a checkout through a symlink. The
rule follows indexed link chains, including relative targets interpreted from
the link's parent. An alias to `data` inside the same allocation stays local.
An alias through a link to the checkout can expose it to a recursive glob,
including one in a callback that receives the temporary directory. Unknown
tinyglobby options can allow hidden entries or case-insensitive matches.

## Rust tests (`language: rust`)

With `language: rust`, the rule checks Rust tests for the same live-repository
coupling without running a JS/TS call graph. It parses `.rs` files in scope
with `syn` and reports test contexts (files under `tests/`, `*_tests.rs` /
`*_test.rs` / `tests.rs`, or items under `#[test]` / `#[cfg(test)]`) that pass a
path derived from `env!("CARGO_MANIFEST_DIR")`, `option_env!("CARGO_MANIFEST_DIR")`,
or `std::env::current_dir()` to:

- built-in directory enumerators (`fs::read_dir`, `WalkDir::new`,
  `WalkBuilder::new`, `glob::glob`, `glob::glob_with`), also under a name that
  `use` imports or renames. A function that the file declares itself is not one;
- configured `entrypoints` functions or methods (such as analysis or test-plan
  entrypoints); or
- configured subprocess `analyzers` via `std::process::Command::new(...)`.

Joining or concatenating a segment from `fixtureDirs` marks the path as bounded
fixture input, so `Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/...")`
passes. The rule keeps the original root and fixture depth across joins,
pushes, parent calls and concatenated path fragments. After `.join("fixtures")`,
`.join("..")` or `.parent()` exposes the repository again. Walking up from
`fixtures/data` to `fixtures` stays bounded.

The rule visits Rust expressions, statements and items inside macros. For
custom syntax such as a `proptest!` strategy it examines nested Rust groups
without expanding the macro. It follows same-file helper returns and reports
unresolved helper calls at scan sites, including imported and qualified calls.
It does not inspect other modules to prove those helpers safe. An unknown
child path can also leave a fixture directory. These uncertain paths produce
advisories by default, while confirmed live paths remain findings.

Non-test production code reading `current_dir()` is not flagged. For
large existing suites, `baselineFile` accepts a versioned shrink-only JSON
baseline and flags any new call or stale baseline entry.

## Native tests (`language: go`, `csharp`, `swift`)

With `language: go`, `csharp`, or `swift`, the rule scans explicitly matched
files using `tree-sitter-go`, `tree-sitter-c-sharp`, or `tree-sitter-swift`:

- **Go (`go`)**: `os.ReadDir`, `filepath.Walk` / `WalkDir` / `Glob`, and
  `ioutil.ReadDir` inside `Test*` / `Benchmark*` / `Fuzz*` functions, honoring
  import aliases, two-value `os.Getwd()` assignments, `t.TempDir()`, `os.MkdirTemp()`, `ioutil.TempDir()`,
  same-file helper returns, `fixtureDirs` (catching `..` escapes), and
  `unresolvedRoot` (`advise` or `report`).
- **C# (`csharp`)**: `Directory.GetFiles` / `GetDirectories` /
  `GetFileSystemEntries` / `Enumerate*` and `new DirectoryInfo(...).*` on
  `Environment.CurrentDirectory`, `AppContext.BaseDirectory`,
  `Directory.GetCurrentDirectory()`, and shared `Path.GetTempPath()`. Owned temp
  subdirectories (`CreateTempSubdirectory`, `Path.Combine(Path.GetTempPath(),
  Guid.NewGuid())`) and `fixtureDirs` pass. `Directory`, `DirectoryInfo` and
  `Path` mean the `System.IO` types also without a `using`, because
  `ImplicitUsings` can import them. A type or `using` alias of that name in the
  file wins everywhere, and a property, field, parameter or local wins inside the
  type or block that declares it.
- **Swift (`swift`)**: `FileManager` `contentsOfDirectory`,
  `subpathsOfDirectory`, and `enumerator` when `Foundation` or `XCTest` is imported, including calls on typed `FileManager` parameters,
  distinguishing `currentDirectoryPath` / `temporaryDirectory` /
  `NSTemporaryDirectory()` from owned `UUID().uuidString` subdirectories and
  `fixtureDirs`.

## Related rules

- [`forbidden-calls`](forbidden-calls.md) bans a configured call from the same
  roots; this rule adds path provenance so bounded fixture I/O stays allowed.
- [`test-no-unmocked-dynamic-imports`](test-no-unmocked-dynamic-imports.md) and
  [`integration-test-no-mocks`](integration-test-no-mocks.md) also select test
  roots through the Vitest catalog.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/test-no-live-repository-scan.md).

With analyzer commands configured, an unknown executable in any supported
Node or Bun launch leaves the scan unanalyzable. This includes later shell
commands and commands hidden by wrappers such as `pnpm exec`. A known, unrelated
executable stays quiet. In Bun shell templates, interpolated strings are
arguments. For example, a semicolon inside an interpolated string cannot
start a second analyzer command.

A direct `new Bun.Glob("*.ts").scanSync()` reads the working tree. Passing
`"."` or `{ cwd: "." }` has the same effect. Constructing the glob alone
reads nothing. The pattern `"*.ts"` stays within `{ cwd: "./fixtures" }`,
but `"../*.ts"` reaches the parent and scans live files.

## Unproven scan inputs

When the rule cannot establish where a scan runs, the diagnostic includes
the argument of the scan itself. For example,
`require("node:fs").readdirSync("src")` scans `"src"`. If multiple calls
share a location and the rule cannot distinguish them, the diagnostic
shows the source at that location. This context cannot prove ownership.

For a glob such as `globSync(pattern, { cwd: base })`,
both the pattern and the working directory matter. A dynamic pattern can
leave a bounded directory, and a literal pattern alone cannot establish
that `base` belongs to the test.
