# `no-mistakes tests why`

Explain the dependency path from a changed file to a selected or skipped test.

```sh
no-mistakes tests why tests/probe.rs --framework cargo --changed src/lib.rs --format json
no-mistakes tests plan vitest --changed-file src/api.mts --full-suite-threshold off --report-size-limit off --format json > plan.json
no-mistakes tests why tests/users.test.mts --plan plan.json
no-mistakes tests why tests/users.test.mts --changed src/api.mts --format json
```

Use this when an agent needs to justify a targeted test set or investigate why
a test was missing.

Key options: `--root`, `--config`, `--tsconfig`, `--changed`, `--plan`, and
`--format text|json` (default `text`).

When no path is found, `--format json` prints `{}`; the text format prints the
`No path found` sentence.

For live Cargo plans, use `--framework cargo` with `--changed` and omit
`--plan` and `--tsconfig`. In Node, call
`await testsWhy({ framework: "cargo", changed: "src/lib.rs", test: "tests/probe.rs" })`.
Omit `framework` with saved `plan` or `planJson`. Cargo fallback steps expose
`fallback_reason` (Node `fallbackReason`) when the plan supplies a reason.
A .NET project or imported MSBuild file that fails to load, or falls back from
MSBuild, affects `tests why` only when the test could belong to it (a `.cs` file,
or a file under the project's folder or in its compile items). For such a test, a
path that was found stays, and the failed path and reason follow any Cargo reason
on that path's first step in `fallback_reason` (Node `fallbackReason`). When no
path is found, the command exits `2` (and Node `testsWhy()` rejects) naming the
failed files. Fix them and rerun, or inspect `warnings` on `tests plan`.
With `--framework cargo`, a source that cannot be read
([`unreadable-source`](../../limits-and-fallbacks.md#source-encodings)) follows
the same rule: a found path names it in `fallback_reason`, and without a path the
command exits `2`. This includes a `.rs` file in a configured package that Cargo
never compiles, such as a sample under `tests/data/`. Without `--framework`, or
with a saved plan, read `warnings` on `tests plan` instead.

For a resource edge, JSON steps include optional `detail` provenance with the
consumer file and sorted literal call sites. This is the same data preserved in
a plan's `via_details` field. Vitest setup steps likewise expose
`{ "type": "vitest-setup", "field": "setupFiles" | "globalSetup" }` in
`detail`.
