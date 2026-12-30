# `no-mistakes tests targets`

Resolve exact runner commands for known test files.

Pass repository-relative spec paths. For example, when
`cove/playwright.config.ts` sets `testDir: "./e2e"`, pass `cove/e2e/bay.spec.ts`.

```sh
no-mistakes tests targets vitest web/app/users/users.test.ts --format json
no-mistakes tests targets playwright tests/e2e/login.spec.ts --format commands
```

`commands` prints shell-quoted test commands, deduped by configured execution
target. This is useful when another tool already selected test files and needs
the same project, package, and environment command construction as
`tests plan`. Vitest `vitest.workspace.*` and `vitest.projects.*` sources are
rendered with `--workspace`, including explicitly configured `.json` project
arrays; ordinary `vitest.config.*` sources use `--config`.

Key options: `--root`, `--config`, `--format`, and `--json`. The framework
is a required positional argument, as in the examples above. Omitted
`--format` defaults to `json`. `--format compact-json` emits compact JSON v1
(`compactVersion: 1`) with repeated warning templates hoisted into `messages`.

Keep a warning's inline `message` when present. Otherwise look up
`messages[warning.type]`, replace every `{file}` with the warning's `file`,
then replace every `line {line}` with `line <line>` when the row has a line number.

Node API: `testsTargets(options)`.

For `dotnet`, every configured project or imported MSBuild file that failed to
load is reported as a `dotnet-msbuild-fallback` warning with its `file` and
reason — in `warnings` for `--format json`, in stdout for `--format human`, and
on `stderr` for `--format commands` and `--format paths`. Without the .NET SDK,
a malformed imported MSBuild file such as `Directory.Build.props` is reported
once under its own path with `(affects ...)`. When every requested file is owned
by a project that loaded, `tests targets dotnet` exits `0` (including `--format
commands`) and `testsTargets()` resolves. When any requested file has no owner
and at least one configured .NET project failed to load, that failed project
could be its owner: `tests targets dotnet` exits `2` (`testsTargets()` rejects)
with an error naming the unowned file(s) and the failed project(s) with their
reasons instead of emitting `unmatched-test`. The generic `dotnet test` target
given to a test-named file when no loaded project is a test project does not
count as an owner there; fix the failed project, or mark the owner `test: true`.

Swift targets use `["swift", "test"]` unless `tests.swift.baseCommands` sets a
literal argv for that declared package. `--package-path` and `--filter` are
still appended, and the lookup does not run the argv.

Cargo targets use the owning visible `Cargo.toml`, its `[package].name`, and
an enabled `--lib`, `--bin <name>`, or `--test <name>` target. Unit modules under
`src/**/tests/` are not integration targets. Custom target paths and disabled
auto-discovery are read from the manifest. Feature-gated targets are omitted
when their required features cannot be established by the planner.

Exact entrypoints and unambiguous target directories establish ownership;
shared library/binary source directories and unrelated integration helpers do
not. Such files retain `targets: []` and a `cargo-target-unresolved` warning.
The commands format rejects warnings instead of printing a partial runnable
plan. Make the owning manifest/entrypoint visible or select a known target
explicitly. This does not run Cargo metadata or infer a repository-wide suite.

Visible exact Cargo target entries outside their declaring package directory
retain that declaring package and selector. When several selected packages
declare the same entry, all enabled targets are returned deterministically.
Configured package scopes still apply to the declaring packages; external
entries do not make neighboring helpers or other packages eligible.
