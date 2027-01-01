# CLI Commands

The [skill](../../../SKILL.md) helps select a command. This index links to its full usage reference.

Prefer JSON for agent parsing and paths for command substitution:

```sh
no-mistakes dependents src/utils.mts --format json
no-mistakes dependents src/utils.mts --test vitest --format paths
```

Global `--jobs <N>` controls the Rayon worker count for commands that parallelize
analysis. It defaults to `0`, which uses `RAYON_NUM_THREADS` when that variable
is a positive integer and otherwise the CPU count. Each process creates the
pool once and does not resize it.

Analysis uses a per-user lock when a [lock location](lock-status.md#lock-locations)
is usable. CPU-intensive CLI and Node/N-API invocations that select the same
lock file run in sequence across repositories. While waiting,
stderr reports `waiting for lock held by <holder> for <n>s`. `<holder>` is the
holder description: `pid <pid>` alone, or that pid plus the cwd, command
basename, and age present on the record. When no holder record can be read,
`<holder>` is `another no-mistakes invocation`. Successful stdout
or JSON output is unchanged. The following
root-global options are inherited by every nested command and may appear before
or after the command name:

- `--timeout <SECONDS>` limits command execution after the lock is acquired.
  The default is `30`; `0` disables the command timeout. The deadline covers
  the whole command, including CPU-bound repository checks. Expiry exits `124`
  and writes `command timed out after <seconds> seconds during <phase>` to
  stderr. `check` reports `check.prepare`, `check.discovery`, `check.parse`,
  or `check.analysis`. Lock timeout stays a separate wait.
- `--invocation-timeout-ms <MILLISECONDS>` opts into one positive millisecond
  budget shared by native lock acquisition and execution. It never extends an
  independently configured command or lock timeout.
  It is opt-in: ordinary command and lock deadlines retain their existing meaning
  when omitted. With this budget enabled, the independent lock timeout starts
  before selecting and opening the lock file. Its deadline is compared with the original
  invocation deadline, which already includes lock-path resolution; the earlier
  deadline determines the reported timeout. Without this option,
  the existing lock-wait timing is unchanged.
  `--profile ci` disables this budget along with the ordinary timeouts.
- `--lock-timeout <SECONDS>` limits how long acquisition may wait. The default
  is `30`; `0` waits indefinitely.
- `--fail-on-lock` fails immediately when another invocation holds the lock,
  overriding `--lock-timeout`.
- `--profile ci` sets `--timeout 0 --lock-timeout 0` for CI jobs that should
  wait for the selected lock and run without a command deadline. Node
  `profile: "ci"` clears any supplied `timeout` / `lockTimeout` the same way.
  Each `ciTopology()` call reads the current workflow and configuration files.

## Paths that do not exist

An empty result means that nothing was found. A path that does not exist gets
an error or a warning instead:

| Input | Result |
| --- | --- |
| `--root` that is not a directory, for any command | `invalid --root: …`, exit 2 |
| A file for `dependents`, `dependencies`, `related`, `flow` or `import-usages` | `not a file: scr/b.ts`, exit 2 (or a warning for an earlier Git deletion in list commands; see below) |
| A file for `queues edges`, `queues related`, `server routes`, `server edges`, `server related`, or Node `serverContracts` (`files`/`roots`) | `not a file: scr/b.ts`, exit 2 (known queue nodes and `/`-prefixed route filters outside `--root` stay accepted, as do extensionless routes under `--root`) |
| `FILE#NAME` for `dependents`, `dependencies --symbols`, `related` or `flow`, when `FILE` does not export `NAME` | ``src/b.ts exports no `nope` ``, exit 2 |
| A missing literal file such as `scr/b.ts` for `react analyze`, `react check`, `react usages`, `swift importers`, `swift test-targets`, `playwright related` or `playwright tests` | Exit 2 with the missing path |
| A changed file for `ci impact`, `impacted-checks`, `tests impact` or `tests plan` | a warning that names the file, exit 0 |

- A deleted file is valid while the Git index or `HEAD` has it. For such
  missing roots, `dependents`, `dependencies` and `related` emit
  `missing-traversal-root` and a stderr warning. In `dependents`,
  `dependencies`, `related` and `import-usages`, a file deleted in an earlier
  commit does not stop the list: the command answers for the remaining files and
  emits a warning (`deleted-entrypoint` diagnostic in graph queries, `warnings`
  in `import-usages`, and stderr). A path Git never knew stays exit 2 when full
  Git history is available. When Git history is shallow (such as a default
  `--depth=1` CI checkout) or Git cannot read the repository (for example,
  without `safe.directory`), Git cannot tell earlier deletions from misspelled
  paths, so those four commands emit the neutral warning (`not on disk and not
  known to Git: deleted earlier or misspelled`) and answer for the remaining
  files. On a branch behind `origin/main`, `git diff --name-only origin/main`
  can list files added on `main` (which `HEAD`'s history does not have, causing
  exit 2 on a full clone); pass `--diff-filter=d` to exclude them and deleted
  files. `tests plan` and `impacted-checks` also look in `--base` (which also
  includes the diff from that revision in the plan). Outside a Git repository, a
  deleted file counts as missing.
- The certain warning (`not on disk; deleted in an earlier commit`) means that
  Git history confirmed an earlier deletion; omit the path if you want a clean
  run.
- `ci impact`, `tests impact` and `tests plan --entrypoint` use the neutral
  warning (`not on disk and not known to Git: deleted earlier or misspelled`)
  for unknown paths. The four list queries also use it when Git history is
  shallow or unreadable. Check the spelling or omit an earlier deletion.
  `ci impact` has no `--base`.
- For `tests plan --changed-file` and `impacted-checks`, a path missing from
  disk and the Git inputs triggers a warning that results may be incomplete.
  Check the spelling. If the file was deleted before `HEAD`, pass a `--base`
  revision that still contains it. After a committed rename, pass the new path
  or use `--base <revision-before-rename>` to include the whole comparison.
  An empty result with this warning does not prove that no tests are affected.
- `dependents`, `dependencies` and `related` also take package names. `flow` and
  `import-usages` take only files and reject package names. A missing name is a
  path if it starts with `.` or `/`, contains `/` and an extension (except
  domain-prefixed Go module paths whose extension is `.go` or not a recognized
  file extension, such as `github.com/nats-io/nats.go` or `gopkg.in/yaml.v3`),
  or ends in a recognized extension such as `.ts`, `.js`, `.sh`, `.svg` or `.vue`.
  Misspelled paths below dotted folders such as `Acme.Web/Scv.cs` are rejected.
  A declared or imported package such as `chart.js` or `lodash/fp.js` stays valid.
  A missing name without an extension, such as `scr/utils`, counts as a package
  and gives an empty result.
- An unknown export is accepted when the file's exports cannot be listed in
  full: it has `export *`, builds its CommonJS exports at run time, assigns
  `module.exports = name`, does not parse, or another file still imports `NAME`.
  With `--relationship call`, `NAME` can be a function that is not exported, so
  it is not checked. A default export is addressed as `FILE#default`, not by its
  local function or class name (such as `src/b.ts#Button`).
- The Node API functions reject or warn in the same cases. Their root error
  starts with `invalid root: `.

## Exit-code contract

| Status | Meaning | JSON `error.kind` |
| --- | --- | --- |
| `0` | Success. | none |
| `75` | Lock contention (`EX_TEMPFAIL`): `--fail-on-lock` found the lock busy, or `--lock-timeout` elapsed while waiting. Retrying later may succeed. | `lock_busy`, `lock_timeout` |
| `124` | The analysis deadline elapsed (`--timeout`, `--invocation-timeout-ms`), matching `timeout(1)`. | `deadline` |
| `2` | Any other error, such as invalid arguments or a lock operation error. | none |

Command-specific codes (for example `dead-exports` or `check` findings) keep
the meanings documented on their pages. A shared `--invocation-timeout-ms`
budget that expires while waiting for the lock is a deadline (`124`, phase
`invocation.lock`), not lock contention.

The lock limits CPU oversubscription across repositories. Use the same
`NO_MISTAKES_LOCK_DIR` for invocations that need to share a lock across
environments with different writable directories.

Errors are written to stderr. Lock messages name the holder:

```text
error: another no-mistakes invocation is already running (held by pid 264 (cwd /work/repo, command `no-mistakes`, held for 12s))
```

The holder records its pid, working directory, executable basename, and start
time in an `invocation.lock.holder` file beside the lock file. It does not
record arguments, which may contain sensitive option or positional values. The
sidecar is best-effort: it remains after normal release or a crash, and may
briefly describe the previous holder while a new holder is acquiring the lock.
Readers report it only when the lock is held. Older records with a full command
line remain readable, so their command value may still contain arguments. New
records are replaced atomically using a unique temporary file (`0600` on Unix).
Interruption during staging can leave `.tmp*` files in the lock directory;
acquisition and status ignore these leftovers.

When `--format json` or the `--json` flag is parsed as an output-format option,
a lock failure or deadline also writes one JSON object to stdout instead of
leaving it empty. This includes deadlines detected at the invocation boundary
and by the watchdog while a command is running. A `--json` token consumed as
another option's value does not select JSON output:

```json
{"error":{"kind":"lock_busy","phase":"invocation.lock","message":"another no-mistakes invocation is already running (held by pid 264 ...)","exitCode":75,"holder":{"pid":264,"cwd":"/work/repo","command":"no-mistakes","startedAtMs":1700000000000,"ageSeconds":12}}}
```

`phase` is the running phase (`invocation.lock`, or for deadlines the active
phase such as `check.prepare`); `holder` is present for lock failures when the
holder record is readable. Successful structured output keeps its existing
schema. Use [`lock status`](lock-status.md) to inspect the holder without
waiting.

Watchdog JSON delivery is best-effort when stdout is blocked or closed: it
must not delay child cleanup or prevent exit `124`.
If its writer thread cannot start, the publication claim is released so the
ordinary error boundary can retry within the bounded output grace period.
The watchdog bypasses Rust's stdout buffer, so ordering relative to buffered
output is not guaranteed. Windows consoles receive Unicode console writes;
redirected files and pipes keep UTF-8 JSON.

Global `--timings` prints invocation phase durations to stderr.
`--verbose-timings` implies timings and adds deterministic work counters.
`--progress` implies timings and periodically emits the set of active phases;
`--progress-interval <milliseconds>` defaults to 1000 and requires `--progress`.
These flags are inherited by every nested command and may appear before or
after the command name. See [Performance diagnostics](diagnostics.md).

## Command Index

| Command | Purpose |
| --- | --- |
| [`dependencies`](dependencies.md) | Files and modules reachable from changed files. |
| [`dependents`](dependents.md) | Files, tests, and modules affected by changed files. |
| [`symbols`](symbols.md) | Named exports and imports, plus configured language declarations. |
| [`import-usages`](import-usages.md) | Direct import usage rows for dependency declaration checks. |
| [`string-literals`](string-literals.md) | Static string values in given files. |
| [`sql-relations`](sql-relations.md) | Relations named by the SQL templates of given files. |
| [`static-call-properties`](static-call-properties.md) | Static property values passed to named constructors and functions. |
| [`importers`](importers.md) | Direct importers of one file, plus a dependents count. |
| [`exports-of`](exports-of.md) | A file's named exports and who imports each. |
| [`dead-exports`](dead-exports.md) | Whether any file still imports or references the given exports. |
| [`call-sites`](call-sites.md) | Call sites of an exported function or class, or proven language references. |
| [`resolve-check`](resolve-check.md) | Whether all imports in one or more files resolve. |
| [`fetches`](fetches.md) | Next.js routes mapped to static fetch API calls. |
| [`flow`](flow.md) | Compact dependency/symbol flow around one file or export. |
| [`data-pw`](data-pw.md) | Find selector-attribute usages of a value across source and tests. |
| [`effects`](effects.md) | Find configured transitive effect call sites from an entry file. |
| [`rsc-callers`](rsc-callers.md) | Find server components/pages that import a component. |
| [`registry-extension`](registry-extension.md) | Summarize how entries register in a registry file. |
| [`check`](check.md) | Configured project-wide checks. |
| [`config`](config.md) | Dump the effective resolved configuration ([`config resolve`](config-resolve.md)). |
| [`lock`](lock.md) | Status of the per-user invocation lock and its holder, without waiting ([`lock status`](lock-status.md)). |
| [`skill`](skill.md) | Print a bundled agent skill's SKILL.md by name, or list the skills (`*-rules` and `no-mistakes`). |
| [`lockfile`](lockfile.md) | Show which packages changed between two lockfile versions. |
| [`tests`](tests.md) | Test plan, impact, explanation, comments, and graphs. |
| [`playwright`](playwright.md) | Playwright route, selector, and assertion coverage. |
| [`react`](react.md) | React component trait analysis and fetch checks. |
| [`queues`](queues.md) | Queue producer/worker graph checks. |
| [`server`](server.md) | Express, Hono, Fastify, Koa, NestJS, Remix, and configured language HTTP route graphs. |
| [`ci`](ci.md) | GitHub Actions impact ([`ci-impact`](ci-impact.md)), env usage ([`ci-env`](ci-env.md)), workflow topology ([`ci-topology`](ci-topology.md)), and revision topology impact ([`ci-topology-impact`](ci-topology-impact.md)). |
| [`impacted-checks`](impacted-checks.md) | Minimal local validation commands for changed files. |
| [`planning-impact`](planning-impact.md) | npm-package CI artifacts from one prepared analysis. |
| [`infra`](infra.md) | Terraform/OpenTofu resource, module, and output relationships. |
| [`postgres`](postgres.md) | PostgreSQL source parsing, catalog generation and lock inventory. |
| [`postgres catalog`](postgres-catalog.md) | Generate independent PostgreSQL schema catalogs. |
| [`postgres lock-inventory`](postgres-lock-inventory.md) | Inventory configured PostgreSQL lock sites against a shrinking baseline. |
| [`postgres parse-sql`](postgres-parse-sql.md) | Parse PostgreSQL sources into statement facts and diagnostics. |
| [`dynamodb`](dynamodb.md) | DynamoDB static access analysis and related utilities. |
| [`dynamodb analyze`](dynamodb-analyze.md) | Extract static AWS SDK DynamoDB access facts for Rust and TypeScript. |
| [`dynamodb budgets`](dynamodb-budgets.md) | Evaluate sanitized DynamoDB metrics against cost and contention budgets. |
| [`swift`](swift.md) | Swift package importers and covering test targets. |

The [graph reference](graph.md) explains shared options and relationship
filters used by the graph commands.

## Deprecated commands

Compatibility commands remain documented here, but new calls should use their
replacement.

| Command | Replacement |
| --- | --- |
| [`related`](related.md) | [`dependents`](dependents.md) |

## Shared Output Formats

Most commands accept `--format json|yml|md|paths|human` plus `--json`.
`human` is for reading, `json` is machine-readable JSON for agents, and `paths` is for
follow-up test or lint commands.

In Markdown check reports, findings and advisories render paths as literal
code spans, including paths containing backticks. Diagnostic text is escaped
so Markdown syntax in a message displays literally.

## Examples And Counterexamples

Good agent inputs are rooted, structured, and scoped:

```sh
no-mistakes dependents src/api.mts#handler --root . --tsconfig tsconfig.json --format json
no-mistakes tests plan vitest --base origin/main --format paths
```

Avoid relying on human output when another tool will parse the result:

```sh
# Counterexample: hard for an agent to parse robustly.
no-mistakes dependents src/api.mts
```

Prefer a narrower relationship when the question is narrow:

```sh
no-mistakes dependencies src/api.mts --relationship import --format json
```

Use [`Graph edges`](../graph-edges.md) for the complete supported edge-kind and
relationship-filter list.

## Categorized directory changes

The [`changes`](changes.md) command group provides local comparison.

[`changes diff`](changes-diff.md) compares caller-provided local trees and emits
semantic IDs for [`tests plan --changes`](tests-plan.md#semantic-change-reports).
