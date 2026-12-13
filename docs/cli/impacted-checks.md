# `no-mistakes impacted-checks`

Return the minimal set of local validation commands to run for a set of changed
files: test commands derived from the [`tests plan`](tests-plan.md) engine plus
generic checks (lint, typecheck, …) from the [`checks`](../configuration/checks.md)
config block.

When a test plan limit excludes eligible tests, each affected framework
reports its own `test-plan-group-truncated` warning. The warning's `file`
identifies the framework and zero-based group, such as `vitest.groups[0]`.
Equal counts across frameworks remain separate.

Generic checks are explicit: the command does not infer lint or formatting
commands from `package.json`, linter configuration, or CI workflows. A selected
test command does not imply that lint has been covered.

This repository configures Oxlint for package JavaScript/TypeScript (including
`.d.ts` declarations) and `vitest.config.js`, JavaScript formatting for package
files and `vitest.config.js`, and CSpell for its documented spelling scope.
Changes to the corresponding tool configuration, root package manifest, or
lockfile also select those checks. Commands use the same whole-project scripts
as CI, without appending changed paths; deleted files still select validation.
Rust source changes under `crates/no-mistakes/src/` select the focused
`cargo test --locked -p no-mistakes --lib architecture` command, including
source deletions and nested architecture tests. Root and crate Cargo manifests,
`Cargo.lock`, `rust-toolchain.toml`, and `.no-mistakes.yml` also select this
command. It runs once without appending changed paths and protects prepared
analysis ownership, canonical graph reuse, and source-session invariants.
Core integration source changes select the core Cargo package. Root Cargo
inputs and designated shared quality fixtures select workspace validation,
which covers the core package when both routes match.
These entries do not model every CI job.

## How it works

When a successful report contains no checks, JSON/YAML include an `empty_result`
object with a stable `code` (`no-changed-files` or `no-impacted-checks`) and
human-readable `message`. The field is omitted from reports with checks. The
CLI is silent by default; `--diagnose-empty` opts into the exact stderr note
`note[<code>]: <message>`. This never changes stdout or the exit status.

Known limitation: an explicit changed path that is a symlink is canonicalized to
its target before glob matching (the shared change-collection step resolves
existing paths for the dependency graph), so a `checks` glob written against the
symlink path may not match. Match against the resolved target path instead.

## Output

Node API: `impactedChecks(options)`. Resolve a relative `diffFile`
from the Node process's current working directory. A `head`
revision requires `base`.
