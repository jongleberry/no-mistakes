# ast-grep Regression Rules

This repo uses [`ast-grep`](https://ast-grep.github.io) for pure structural
(AST-shape) checks over this repository's Rust and JavaScript source, in addition to
`no-mistakes check` (which answers graph-aware and config-aware questions
about the _codebases `no-mistakes` analyzes_, not about `no-mistakes`'s own
source).

## Why `ast-grep`, not a native `no-mistakes check` rule

`plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md` draws the line:

> `no-mistakes` answers **graph-aware** and **config-aware** queries. It does
> not ship a structural pattern matcher. For a pure structural blast-radius
> question — matching an AST shape regardless of the import graph — reach for
> `ast-grep` directly.

The rules below are exactly that: "does this expression have shape
X?", with no dependency-graph or project-config awareness required. That
places them on the `ast-grep` side of the tool boundary, run at pre-push/CI
time, rather than as a new native Rust-source `no-mistakes` rule.

## Project layout

- `sgconfig.yml` (repo root) — points `ruleDirs` at `.ast-grep/rules`,
  `utilDirs` at `.ast-grep/utils`, and `testConfigs` at `.ast-grep/rule-tests`.
- `.ast-grep/rules/*.yml` — one rule per file.
- `.ast-grep/utils/*.yml` — shared matchers referenced with `matches`.
- `.ast-grep/rule-tests/*.yml` — `valid`/`invalid` snippets per rule, run via
  `ast-grep test --skip-snapshot-tests` (no `fix:` is used by either rule, so
  there is nothing to snapshot).
- `.ast-grep/check-included-rust.py` — finds literal Rust `include!` targets
  outside `fixtures/` and `test-cases/` and runs rustfmt on each. The check
  lists missing files and fragments that cannot be parsed on their own.
- `.ast-grep/included-rust-baseline.txt` — lists existing formatting differences.
  Format new files before pushing. When you format an existing file, remove
  its path from this list. The baseline can only shrink.
- `.ast-grep/inline-fixture-write-allowlist.txt` — justified runtime exceptions.
- `.ast-grep/inline-fixture-write-baseline.txt` — the completed migration's empty
  baseline. Keep the file empty; it cannot grow again.
- `.ast-grep/check-inline-fixture-writes.py` — gates the fixture-write ban.
- `.ast-grep/raw-path-string-baseline.txt` — shrink-only `<path> <count>` baseline for raw path string handling outside `no-mistakes-invocation`.
- `.ast-grep/discarded-source-read-baseline.txt` — shrink-only `<path> <count>` baseline for discarded source read errors.
- `.ast-grep/check-raw-path-strings.py` — gates `no-raw-path-string-outside-platform-crate` and `no-discarded-source-read` against their baselines.

Run locally:

```sh
ast-grep test --skip-snapshot-tests
ast-grep scan --off=no-inline-test-fixture-write --off=no-inline-test-fixture-write-cfg --off=no-raw-path-string-outside-platform-crate --off=no-discarded-source-read
python3 .ast-grep/check-included-rust.py --base "$(git merge-base HEAD origin/main)"
python3 .ast-grep/check-inline-fixture-writes.py --base "$(git merge-base HEAD origin/main)"
python3 .ast-grep/check-raw-path-strings.py --base "$(git merge-base HEAD origin/main)"
```

All rules but one use `severity: error`, so a plain `ast-grep scan` exits
non-zero on any finding. `no-discarded-source-read` is a `hint`: its baseline
still has entries, and an older checkout's hook scans without turning it off.
Pre-push and CI turn the rules that have a baseline off in that scan. The
checkers above are what fail a new violation. Pass the pull request's base
commit, or the merge base with `main` as the pre-push hook does. The first
revision that adds the baseline skips the shrink check because the file
is absent at that base. An empty file is an existing baseline, not an absent
one: after completion, any new baseline path fails the gate.

## Suppression

Use `ignores:` on the rule for a file that is the documented fallback itself. To
excuse one call in a file, put `// ast-grep-ignore: <rule-id>` directly above it
and the reason on the line above that, so the rest of the file stays checked.

Each `ignores:` entry is a repo-relative path or glob. `ast-grep scan` skips those files
for that rule only. The same entry does not apply to `ast-grep test` snippets,
which only check the structural match.

Add an entry only for the documented owner of a fallback, or for a test-only
helper the rule text already names. An ignored file hides every later match in
that file, so review its diff for the regression the rule exists to catch.

The discarded-source-read, platform-cfg and raw-path rules reserve
`tests_*.rs` for test-only modules. The workspace coverage test follows Rust
module declarations from library and binary roots, including `#[path]` and
literal `include!` targets. A feature such as `test-support` can enable a
module without `cfg(test)`, so it still needs a production name.

## Rules

### `no-duplicate-test-runner-sources`

ESLint rules should select the matching set from `test-modules.js` when
several test runners share an API. The guard checks arrays of runner source
strings and paired equality or inequality tests on the same expression.
It allows framework-specific checks such as Vitest configuration APIs and
the handling of fulfilled Error values.

### `no-unscoped-repository-markdown-read`

Flags literal Markdown paths in Rust repository-root joins, file reads, and
`include_str!` or `include_bytes!` calls when the path is outside the
[Rust CI input folders](development/ci-builds.md#rust-markdown-inputs).
The Rust docs test helper checks resolved paths for its dynamic reads.

### `no-unscoped-repository-input-read`

Flags literal repository paths in `read_root`, `repo_root().join`, joins on a
repository root, `CARGO_MANIFEST_DIR` joins, and `include_str!` or
`include_bytes!` calls when the path is outside the
[Rust input allowlist](development/ci-builds.md#rust-input-allowlist). A pull
request that changes such a path would skip the test that reads it. Add the path
to the allowlist and to the rule's regex, or read a saved fixture instead.

### `no-ungated-directory-walk`

Flags raw `std::fs::read_dir(...)`, `fs::read_dir(...)`, `WalkDir::new(...)`,
or `walkdir::WalkDir::new(...)` call expressions
under `crates/no-mistakes/src/**`. Neither has `.gitignore` awareness beyond
whatever directory names get hardcoded into a denylist, so an unguarded
recursive walk can descend into huge generated/vendored directories
(`node_modules`, `.next`, build output) that `git ls-files` would never
surface — see `crates/AGENTS.md`'s "Never walk the tree without `.gitignore`
awareness" section for the full explanation and the preferred fix order
(derive from the git-visible file list first; fall back to the `ignore`
crate's `WalkBuilder` only outside a git repo).

The rule has no file-level exemptions. Non-git fallbacks must use the `ignore`
crate, and bounded discovery must derive from the shared git-visible candidate
list so later edits cannot introduce an unchecked recursive walk inside an
exempt file. Isolated fixture tests derive file names from the tracked-fixture
inventory when a Git index is available, with the `.gitignore`-aware `ignore`
walker as the source-archive fallback, rather than using a raw `read_dir`
exemption.

### `no-cache-disabling-builder`

Flags a consuming builder method (`fn foo(mut self, ...) -> Self`) whose body
assigns `false` to a field whose name looks cache-related (matched via a
`regex` constraint on the captured field, e.g. `cache_enabled`), as an
undocumented side effect of configuring something unrelated. See
`crates/AGENTS.md`'s "Verify a builder method doesn't silently disable an
existing cache" section — this is the exact shape of the historical
`ImportResolver::with_visible` bug, where setting a visible-file set also
silently set `cache_enabled = false`.

Methods named `without_*`, `no_*`, or `disable_*` are exempted (a `NAME`
constraint using `not: { regex: "^(without_|no_|disable_)" }`) — those names
signal an intentional, explicitly-named opt-out (e.g. `without_cache()`) and
should stay clean.

Known limitation: this only catches a `false` literal assigned directly to a
matching field inside the builder's own body. It will not catch the same side
effect performed indirectly (a helper method call, `std::mem::replace`,
`Option::take`, etc.).

### `no-direct-route-matching`

Graph edge producers that compare methods or prefer plain siblings independently
can disagree about which handler serves HEAD. In the dependency and Playwright
graph modules, only `select_route_targets` may name `call_method_matches_route`
or `prefer_plain_siblings`. Other producers use that selector or
`matching_http_routes` so they share the same fallback decision.

### `no-direct-playwright-route-scan`

Flags any identifier or field name `collect_routes`,
`collect_routes_from_visible_paths`, or `collect_routes_from_snapshot` under
`codebase/dependencies/graph/**`, the `DepGraph` edge-producer directory.
The match is the name, so it covers a fully qualified call, a `routes::` or
`super::` path, a bare call, a method or field form such as
`receiver.collect_routes()`, a `use` (including `use ... as` and a grouped
`use` list), and a function reference that is not called. A longer name such
as `collect_route_edges` does not match. A comment or a string literal that
only mentions the name does not match.

`get_or_compute_playwright_routes` (`graph/fact_lookup.rs`) is a _no-key_
shared cache: every caller within one `no-mistakes check` invocation wants
the exact same app-wide Playwright route scan, so there is never a
legitimate reason for an edge producer to name those scans directly. See
`crates/AGENTS.md`'s "Edge producer smell" note — this is the exact shape of
the historical `collect_playwright_route_edges` bug, which independently
re-ran the entire app-wide route scan the `playwright` rule's own check
pipeline already shares.

`collect_routes_from_snapshot` is the Playwright snapshot entry point. The rule
covers the shared graph and Playwright graph producers so both use the
request-scoped route cache.

`edge_playwright_routes.rs` delegates the cache/fallback decision to the
Playwright analysis pipeline's shared route helper. That helper passes the
scan through `facts.get_or_compute_playwright_routes` whenever facts exist
and computes the same routes directly only for a `None`-facts fallback, so
the rule needs no file-level exception for that legitimate path.

A scan function re-exported under a different name from outside `graph/**`
never spells these identifiers, so this rule does not see that call. Keep the
scan names on the shared cache path instead of aliasing them into an edge
producer.

### `no-line-scanned-suppression`

A rule that decides on its own whether a finding is suppressed has to see the same
comments as the shared filter and the audit. `unique-exports` once read them line
by line. An apostrophe in JSX text then hid a comment from the rule but not from
the audit, so one comment gave two contradicting findings. The rule bans new
callers of the line scanner outside the shared list and two rules that only ask
about the first line, which no earlier line can hide.

### One-pass gateway guards

Four narrow rules protect the shared analysis boundary:

- `no-direct-source-read` covers the TS/JS shared-fact directories, all
  `codebase/queries` source consumers, the demand-driven import traversal,
  shared traversal fact seeder, and prepared integration-runner config readers,
  and requires the canonical `SourceStore` gateway: `read_source_path` for
  language source, `read_path` for a strict format.
  It deliberately does not flag Markdown, YAML, lockfile, or other document
  readers.
- `no-direct-oxc-parser` blocks new OXC parser construction outside the TS
  facts crate. Its companion `no-direct-oxc-parser-owner` covers that crate and
  permits construction only inside the exact parser adapter owner function
  rather than exempting the whole adapter file.
- `no-rule-test-filter-discovery` keeps check rule runners on the shared test filter so a rule cannot launch MSBuild again for each application.
- `no-aggregate-standalone-analysis` covers aggregate `check`,
  `analyzeProject`, and impacted-check aggregation paths. It rejects standalone
  discovery, resolver, graph, fact, or extractor calls that bypass prepared
  invocation state. `impacted_checks` lives in
  `crates/no-mistakes-test-plan/src/impacted_checks/` (with its own
  `files`/`ignores` entries in the rule); update the rule's `files`/`ignores`
  if those files move again.

The analysis clock policy is enforced by Clippy `disallowed_methods` in
`clippy.toml`; documented expectations identify observer and deadline clock owners.

These rules use exact path allowlists. They are intentionally narrower than a
blanket ban on reads or parser libraries because non-source documents and
bounded string-only adapters are valid inputs.

### Prepared-analysis regression guards

The following path-scoped rules protect performance and DRY boundaries that
generic Rust/JS patterns can observe:

- `no-unprepared-domain-fact-collection` reserves
  `collect_domain_facts` for the canonical TS fact gateway's per-file
  extraction submodule. Its companion `no-domain-fact-collection-owner` covers
  that submodule and permits the operation only inside the exact per-file
  extraction owner function rather than exempting the whole file. The unified
  check-fact pass declares its graph fact plan there and consumes the prepared
  facts from the same per-file program; every leaf consumer must use those
  prepared facts.
- `no-reverse-query-standalone-index` covers `codebase/queries/**`. Reverse
  queries may not rediscover graph files, including in the projection owner.
  Its companion `no-reverse-query-leaf-projection` prevents query leaves from
  collecting TS facts or building `SymbolIndex`; those operations belong only
  to the prepared build owner in the `reverse` module. The reverse
  implementation itself is covered by `no-reverse-query-projection-owner`,
  which permits those operations only inside the three projection owner
  functions rather than exempting the whole owner file. Prepared inputs are
  reusable only when their resolver catalog, candidate files, fallbacks, and
  relationship filters preserve the query's semantics; the structural rules
  cannot prove that equivalence, so `AGENTS.md` additionally requires
  baseline-field parity tests
  when an additive flag introduces a broader analysis scope.
- `no-std-hashmap-call-indexes` covers `graph/edge_calls.rs` and
  `graph/edge_calls/**`. Interned callable-index keys (lexical
  `(scope, name)`, `CallableId`, import/export locals) must use
  `crate::fx` maps, not `std::collections::HashMap`/`HashSet`. FxHash
  aliases have no `new()`; `HashMap::new()` in this directory is always
  SipHash. Public or untrusted keys elsewhere still use SipHash (`fx.rs`).
- `no-std-hashmap-extract-collector` covers `dependencies/extract.rs` and
  `dependencies/extract_*.rs`. The per-file import walk uses the same
  interned keys; look up names with `&str` on nested FxHash tables, not
  `get(&(scope, name.to_string()))` on a SipHash `(scope, String)` map.
- `no-java-symbol-parent` guards `java_symbols` and `walk_children` in
  `lang_frontends/correspondence_symbols.rs`. Tree-sitter searches from the
  root for `Node::parent()`. Repeating that search for each named child can
  make the walk quadratic without changing the symbols. Pass the parent from
  the traversal instead. The separate `ancestors` helper supports targeted
  Go scope checks and remains outside the rule.
- `no-global-edge-vector-dedup` protects canonical graph finalization in
  `edge_index/build.rs`. A full `edges` vector there must be produced by the
  normalized-adjacency flatten, not globally sorted and deduplicated after the
  fact. Deduplication belongs to per-source adjacency normalization or
  `EdgeIndex`'s keyed batch insertion.
- `no-temporary-arc-symbol-facts` protects shared `FileSymbols` ownership.
  `TsFileFacts.symbols` is `Arc<FileSymbols>`; assigning a deep-cloned inner
  table or wrapping `ts.symbols.clone()` in a new `Arc` duplicates export and
  import tables across check and graph facts. Clone the `Arc` instead. The
  standalone collector may wrap extraction in `Arc::new` once.
- `no-handwritten-json-napi-wrapper` protects the stable Rust N-API
  registration surface, including the query and infrastructure modules.
  Direct `AsyncTask::new(JsonTask::new(...))` functions must be registered via
  `json_binding!` so the libuv/task/name policy has one implementation.
- `no-handwritten-js-json-wrapper` protects the two Node facades. A direct
  static or computed `native.*` JSON parse wrapper — including Buffer-based
  native input — must use the shared `callJson`/`createJsonApis` descriptor
  path instead.

Prepared-symbol catalog reuse is protected primarily by fixture-backed
observer tests because its ownership is semantic rather than a single stable
constructor shape. The Rust/JS wrapper rules above only catch their exact
direct boilerplate; parity tests still cover alias, re-export, and
descriptor-resolution semantics.

Overlapping import-only `analyzeProject` `dependencies` reports must parse each
reachable file once, build one import graph, then project. Preparation seeds
that graph from the union of report roots; `reports.par_iter()` only runs
`deps_of`. Mixed ineligible reports (`includeSymbols`, `workspace`, dependents)
must seed the canonical graph on the preparing thread as well — nested rayon
inside `par_iter` deadlocks when one worker builds `graph_shared` and another
waits on its `OnceLock`. ast-grep cannot see that cross-function shape, so
`overlapping_import_only_dependency_reports_parse_each_file_once` locks
`parse.files` to the unique reachable set,
`overlapping_import_only_reports_share_one_graph_and_shared_neighbors` locks
`graph.builds` to 1 with per-report closures,
`import_only_reports_project_from_one_lazy_graph` requires the seed and
`lazy_import_graph` projection, and
`mixed_graph_reports_seed_canonical_graph_before_parallel_projection` requires
the canonical-graph seed before report execution.

### `no-process-spawn-in-file-loop`

Flags `Command::new` and `std::process::Command::new` inside `for`, `while`,
or `loop` bodies, and inside braced iterator closures, in production source.
`.iter()` and `.par_iter()` cover `map`, `for_each`, and `filter_map`.
`.into_iter()` covers `map` and `for_each`. `.into_par_iter()` covers `map`,
`for_each`, and `filter_map`. An expression-bodied closure is outside those
patterns. Process startup
must be batched once per invocation or replaced with
an in-process parser/resolver. A canonical one-shot Git discovery subprocess
outside those shapes remains valid.

### `no-inline-test-fixture-write` and `no-inline-test-fixture-write-cfg`

These two rules are one ban. They flag `std::fs::write`, `fs::write`,
`create_dir_all`, `File::create`, and an `OpenOptions` `.create(...)` call in
Rust test code. `no-inline-test-fixture-write` applies to `tests.rs`,
`*_tests.rs`, and files under a `tests/` directory.
`no-inline-test-fixture-write-cfg` applies the same calls inside a
`#[cfg(test)]` module, function, or impl,
including `#[cfg(all(test, ...))]` and `#[cfg(any(test, ...))]`, with up to two
attributes between the cfg attribute and the item. A later production item in
the same file is not flagged. Sample projects under `fixtures/` and
`test-cases/` are ignored.

`create_dir` (one directory) and `Write::write` are outside this ban. A bare
`write(...)` call is also outside it, so `Write::write` stays legal.

The checker also scans shapes the path globs miss: a `#[cfg(test)] mod name;`
file (including `#[path = "..."]`), a child `mod` that stays inside a test
file's module directory (including `#[path]`, and skipping `#[cfg(not(test))]`
and paths that point back at production code), and an `include!` slice reached
from a test file. Copy helpers under `crates/no-mistakes/src/test_support/` are outside
those shapes. Use them, or the per-crate fixture helper, to copy a saved
fixture into a temp directory.

`.ast-grep/inline-fixture-write-allowlist.txt` lists files that must create
files at runtime. Each line is `path`, `copy` or `runtime`, and a one-line
justification. A `copy` entry may only call `create_dir_all` while copying a
saved tree. A `runtime` entry covers permissions, locks, symlinks, concurrent
writes, or bytes that cannot be committed. Do not add fixture content writes
to an allowlisted file. The completed migration leaves
`.ast-grep/inline-fixture-write-baseline.txt` empty. Every non-allowlisted write
now fails, and paths cannot be added back to that baseline. AST analysis uses
a distinct diff base when available. Without one, it requires an empty
baseline directly.

### `no-cli-binary-in-library-tests`

Library and unit-test code under `crates/*/src/` must build without a CLI
binary so `cargo test -p <crate> --lib` works locally (the invariant from
[#2362](https://github.com/jongleberry/no-mistakes/pull/2362) and
[#2419](https://github.com/jongleberry/no-mistakes/pull/2419)). The rule rejects
`env!("CARGO_BIN_EXE_*")` and `option_env!("CARGO_BIN_EXE_*")` (also
`std::`-qualified or nested inside another macro such as `assert!`), and
`assert_cmd` `cargo_bin`, `cargo_bin!` and `cargo_bin_cmd!` lookups there, including raw-string and bracket-delimited `env!` forms and qualified `cargo_bin(...)` calls nested in macro arguments. Cargo defines `CARGO_BIN_EXE_<name>` only when it
builds integration tests under a crate's `tests/` directory, so the rule does
not scan them and the CLI suites keep using `env!("CARGO_BIN_EXE_no-mistakes")`.

Runtime reads and writes of the variable name stay allowed: production code may
test whether it is set, and unit tests that re-run their own test binary may set
or remove it, because neither needs a built CLI.

Counterexample, rejected:

```rust
let bin = env!("CARGO_BIN_EXE_no-mistakes");
```

Fix: call the library function directly, or move the test under the crate's
`tests/` directory. The rule has no inline suppression.

### `no-platform-cfg-outside-platform-crate`

Flags OS-specific `#[cfg(...)]` / `#[cfg_attr(...)]` attributes (excluding
test-gated attributes containing `test`), `cfg!(...)` macro invocations, and
`std::os::{unix,windows,fd,linux,macos}` imports or paths in production Rust
source outside `crates/no-mistakes-invocation/`. All explicit OS branches belong
behind OS-neutral helpers in `no_mistakes_invocation::platform` so native macOS
and Windows CI can be gated on platform-crate changes (#5823, #5818).

Test files remain temporarily ignored until #5824 moves Windows path tests into
the platform crate.

### `no-raw-path-string-outside-platform-crate`

Flags raw path string operations outside `crates/no-mistakes-invocation` (#5824):
`.to_string_lossy()`, `.replace('\\', "/")`, `std::path::MAIN_SEPARATOR` /
`MAIN_SEPARATOR_STR`, and `Path::join` on repository-relative strings
(`Path::join`, `Path::new`/`PathBuf::from` + `.join`, `root.join(...)`,
call-result receivers such as `repo_root().join(...)` and
`ctx.root().join(...)`, and nested path-literal `.join("a/b")`). The join
heuristics exclude receivers whose parameter or visible preceding local binding
is typed or constructed as `RepoPath` or a URL type, plus direct
`RepoPath::...` / `Url::...` receiver chains, because those `.join` calls are
not raw `Path` joins. A same-name closure parameter that is not typed as
`RepoPath` or a URL type shadows that positive evidence inside the closure.
Pre-push and CI turn this rule off in the blanket `ast-grep scan` and run
`.ast-grep/check-raw-path-strings.py` against
`.ast-grep/raw-path-string-baseline.txt`, which can only shrink per file count.

Fix: represent repository-relative paths with `no_mistakes_invocation::RepoPath`
and convert to/from OS paths at I/O boundaries using `RepoPath::from_os_path`,
`RepoPath::to_os_path`, `RepoPath::relative_os_display`, or
`RepoPath::slash_os_display`.

### `no-discarded-source-read`

Flags a read (`read_path`, `read_source_path`, `read_source`,
`read_prepared_or_open`, `read_any_encoding`) whose error is thrown away. The
file then disappears from the result, and a user sees an incomplete answer that
looks complete. That was the most frequent defect of two months that a static
check could have stopped (#8770), and `clippy::unused_result_ok` does not see
it, because the text itself is used.

```rust
let source = sources.read_path(path).ok()?; // flagged: the error is lost

let source = match sources.read_source_path(path) {
    Ok(source) => source,
    Err(error) => return Err(read_failure(root, path, rule, &error)),
};
```

The rule covers `.ok()`, `.unwrap_or(..)`, `.unwrap_or_default()`, `.map_or(..)`,
`.is_ok_and(..)`, `.unwrap_or_else(|_| ..)`, `let Ok(..) = .. else`,
`if let Ok(..)`, `while let Ok(..)`, `if let Err(_)`, and a `match` with an arm
that drops the error. A name such as `|_error|` is the same as `|_|`. Steps
through `.map(..)` and `.and_then(..)` do not hide the read, because the error
passes through them.
`.map_err(..)` ends the search when its closure sees the error, because it can
report it. `.map_err(|_| ..)` does not: the error is gone.
A closure, arm or `else` block that returns an `Err` of its own passes, because
the failure is still reported. Every way out must do so: a block that also has
`return Ok(None)` or `continue` is flagged, and so is a `match` with one arm that
returns `Err` and another that drops the error. A `match` passes when an arm
binds the error and does more than return it, such as reporting a file that the
user named, because that arm shows that the failure was considered. An arm such as
`other => other` or `other => other?` hands the error on, so it drops nothing.
`.is_ok()` and `.is_err()` pass too: there, whether the file can be read is the
answer.

Two helpers in `no-mistakes-rule-kernel` return no error on purpose.
`reread_source` is for text this run already read, or whose failure another read
reports. `read_language_source` is for the rules that document skipping an
unreadable file. Each excuses its one call with an `ast-grep-ignore` comment.
Elsewhere, put the reason why the failure cannot mislead a user above that
comment. Do not add a helper that returns `Option`: it hides the error from this
rule, and one such helper lost the links of Markdown files (#8925).

The rule does not see:

- a read error stored in a variable first
- a read hidden behind another function that returns `Option`
- a read dropped by iterating the `Result`: `.flat_map(|path| sources.read_path(path))`,
  `.map(|path| sources.read_path(path)).filter_map(Result::ok)`,
  `read_path(path).into_iter()` and `for text in sources.read_path(path)`

## Adding more rules of this shape

1. `ast-grep new rule -y -l rust <id>` from the repo root creates a stub in
   `.ast-grep/rules/` (and a stub test in `.ast-grep/rule-tests/`).
2. Iterate against real code with `ast-grep scan --rule .ast-grep/rules/<id>.yml <path>`
   before wiring it into `files`/`ignores`/`sgconfig.yml`. Pattern matching in
   ast-grep is structural, not fuzzy: a `pattern:` combined with a `kind:`
   generally needs to include tokens like `pub`/`mut` explicitly if the target
   has them, or you'll get silent zero matches — verify empirically, don't
   guess.
3. Add `valid`/`invalid` cases to `.ast-grep/rule-tests/<id>-test.yml` and
   confirm with `ast-grep test --skip-snapshot-tests`.
4. Only allowlist a file via `ignores` when it is the documented fallback
   itself. An ignored file hides every later match, so excuse a single call with
   an inline comment instead ([Suppression](#suppression)).
5. `ast-grep scan` is already wired into `.husky/pre-push` and into the
   `ast-analysis` job in `.github/workflows/ci.yml`. A new rule under
   `.ast-grep/rules/` is picked up by that scan. The inline fixture-write,
   raw-path-string and discarded-read rules are the exception: the scan turns them off and
   `.ast-grep/check-inline-fixture-writes.py` /
   `.ast-grep/check-raw-path-strings.py` enforce their shrink-only baselines.
