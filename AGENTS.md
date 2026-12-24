## Design principles

Goal: AI-powered AST-based codebase intelligence for AI Agents.

- This repository is for agents. `docs/` explains why a feature or rule exists
  and the outcome it gives, for humans. How to use, configure, fix or suppress
  it belongs in the agent skill (`plugins/no-mistakes/skills/no-mistakes`, in
  `SKILL.md` or its bundled `references/`). Skills bundle every reference to this
  repository's own docs and never send an agent to a web page for them. Regenerate bundled docs copies with `node scripts/skill-references.cjs --write`.

- Determinism + Heuristics over Probabilistic AI
- CPUs are cheaper than GPUs
- Local over Remote
- Stateless across runs — no filesystem caches, databases, or services. In-memory
  per-run memoization and shared fact maps are allowed to avoid duplicate work.
- One pass per invocation — discover files once, parse TS/JS once for the requested facts, then reuse those facts across graph construction and checks.
- Cache only in memory — parsed facts, resolver lookups, traversal results, and forward/reverse dependency maps may be cached during a run, but never persisted.
- Build one canonical graph — relationship features should produce typed edges in the shared dependency graph instead of maintaining separate graph shapes.
- Keep platform-specific code (OS `cfg`, `cfg!`, `std::os::*`) in `no-mistakes-invocation`, so native macOS/Windows CI runs only for platform changes. Rule: [`no-platform-cfg-outside-platform-crate`](docs/ast-grep-rules.md#no-platform-cfg-outside-platform-crate).
- Programmatic API parity — every stable `no-mistakes` CLI capability must expose
  an equivalent N-API interface. Downstream tools should call structured
  in-process APIs instead of shelling out, avoiding repeated graph builds,
  output parsing, subprocess overhead, and flaky runs.
- N-API functions must be asynchronous. CPU-heavy analysis must run through
  libuv async tasks and JS-facing helpers must return promises rather than
  blocking the Node event loop.
- Fully parallel, deterministic output — independent file analysis and domain
  checks use rayon/concurrent structures, then sort/merge before rendering.
- Narrow by configuration: analyze only configured locations (project roots,
  `include`) and targets (executor imports, factories, tags), not every file,
  call, or string that looks like one. Declare a scope once and share it. No
  hardcoded conventions; repo-wide or full-suite fallback is explicit opt-in.
  See [narrowing](docs/why.md#narrowing).
- Change the code, not the analyzer: rules ban hard-to-parse code (indirection,
  dynamism, runtime mutation) and name a static rewrite; see [why](docs/why.md).
- Test plans: recall over precision. Graphs: honest. `check` rules: no false
  positives; what cannot be judged goes through `unanalyzable`, never as an
  ordinary finding or silently. [Why](docs/why.md#test-plans-graphs-and-checks).
- Tolerate input like the language's compiler: decode lossily, keep read and
  parse failures scoped to the file, and analyze the rest. Never abort a whole
  query over a file the compiler accepts; report files that still cannot be
  analyzed in a structured field with a warning, and fail only when such a
  file could change the answer.
- Parse with a library: use a real parser crate per language or format (oxc,
  syn, sqlparser, serde_yaml, toml, a maintained grammar), not hand-written
  line scanners or lexers. Line scanning needs a stated reason no library
  exists. See [why](docs/why.md#parse-with-a-library).
- Reduce Agent token usage
- Allow custom error messages for agents
- Automatically fix when possible
- ESLint/oxlint rules are best effort and single-file: skip what they can't parse or judge, silently (never `unanalyzable` or other noise), and never parse other files; cross-file checks belong in the Rust `check`.

## Prepared analysis ownership

One request-scoped session per CLI/N-API/runner call owns the file inventory,
`SourceStore`, declared facts, resolver projections, and canonical graph. Lower
layers borrow them and never re-read, re-parse, re-resolve, or build a private
graph. Details:
[crates/AGENTS.md](crates/AGENTS.md#prepared-analysis-source-session-ownership-and-relationship-projection).

- Distinct resolver/catalog projections (e.g. codebase vs test-runner
  resolution) may coexist but share the inventory, sources, and fact pass. Each
  output field uses the projection that defines its semantics; catalog, file
  universe, config fallback, and filters are part of that semantics, so a
  broader runner/project catalog never answers an ordinary codebase query.
- Additive CLI flags must not change existing report fields (`testImpact` must
  not change `directImporters`). When one widens resolver scope, add a fixture
  parity test with the flag off and on.

## Context Management

- By default, show minimum output
- When showing errors, explain what the error is, where it is, how to fix it. For `check` rules, explain why this check exists.

## Development

- General engineering rules (regression tests, comments, renames, diff re-reads, shared-machine builds) live in the ratchet-stack skills: ratchet-workflows (debugging, implementing-changes, documentation) and ratchet-code:rust-authoring. Explain why and goals in `docs/*`; for shared machines see [Contributing](CONTRIBUTING.md#shared-machines-and-memory).
- Keep Rust source files within 200 physical lines and test files within 500.
  Audit with `wc -l`; `rust-max-lines-per-file` counts code lines, so passing it
  does not establish this. See the [rule](docs/rules/rust-max-lines-per-file.md).
- Don't run `rustup update`: machine maintenance updates the shared toolchain, and
  parallel sessions that update it break each other's builds.
- Continuously add test fixtures for cases you find. Which tree (`test-cases/` or `fixtures/`) a suite loads is in [Contributing](CONTRIBUTING.md); add to the tree its loader reads.
- Do NOT create fixtures inline in test code (`fs::write`, `std::fs::write`,
  `create_dir_all`, `File::create`, or `OpenOptions` `.create`). Save the files
  under `fixtures/` or `test-cases/` and load them through the per-crate fixture
  helper or a `crates/no-mistakes/src/test_support` copy helper such as
  `materialize_saved_fixture`. `no-inline-test-fixture-write` and
  `no-inline-test-fixture-write-cfg` enforce this for `tests.rs`, `*_tests.rs`,
  `tests/**`, `include!` slices of those files, child `mod`s of those files,
  and `#[cfg(test)]` modules ([ast-grep rules](docs/ast-grep-rules.md)). Runtime exceptions need a one-line
  justification in `.ast-grep/inline-fixture-write-allowlist.txt`. Existing
  violations are listed in `.ast-grep/inline-fixture-write-baseline.txt`; that
  list can only shrink. Add no fixture writes to an allowlisted file.
- Rule output tests commit file snapshots; review those diffs like code.
  Regenerate only on purpose with `INSTA_UPDATE=1 pnpm run snapshots -- <filter>`
  or `cargo insta review`. ESLint fixtures use Vitest `toMatchFileSnapshot`
  (`pnpm exec vitest run <test> -u`). Details: [Contributing](CONTRIBUTING.md).
- When replacing an analyzer or graph pipeline, compare old and new behavior
  explicitly for public output shape, config fallback, rewrites, and route or
  selector index construction before opening a PR.
- In changed production code, prefer small helpers or refactors that avoid
  hard-to-cover defensive branches.
- When rejecting an automated review suggestion, add the rationale to the PR's
  Shepherd Journal before resolving the thread.
- Every `no-mistakes` rule supports `no-mistakes-disable-file` (never
  `guardrails`), plus `-disable-line` / `-disable-next-line` where findings
  have lines.
- After cargo builds in a throwaway worktree, `rm -rf <workspace-root>/target`
  (not `cargo clean`, which may follow `CARGO_TARGET_DIR`), after any Criterion
  baseline comparison finishes. Never delete the main workspace `target/`.
- Avoid longer CI critical paths ([CI builds](docs/development/ci-builds.md)).
- Performance measurement rules and gates:
  [core performance guidance](crates/no-mistakes/AGENTS.md).
- A PR description shows how the change behaves: a saved-fixture input, the exact command, and
  its full output before and after. A case table or elided output does not count.

### Public surface checklist

A feature is not done until the matching rows land in the same change. Do not
land a CLI or N-API capability without the binding, types, docs, and fixtures
in that PR.

- **Rust library** — the entrypoint, rule, or planner that implements the
  behavior.
- **N-API** — async binding (`json_binding!`), JS facade, and
  `packages/no-mistakes/*.d.ts`. New or widened unions, option fields, and
  report types that callers need to name must be `export`ed. Do not leave a
  public contract only as `SomeType['field']`.
- **Docs (required, not optional)** — `docs/rules/*` says what a rule
  catches, why, with an example and counterexample; the skill's
  `references/rules/<id>.md` carries configuration, new options, fix and
  suppression. `docs/cli/*`, `docs/configuration/*` and `docs/node-api.md`
  (CLI mapping and runtime export table) give purpose and outcome; usage goes
  in the skill references. Also `docs/eslint-rules/*` for lint rules,
  `docs/graph-edges.md` for new edge kinds or filters, `docs/feature-parity.md`
  when language or framework surface changes, and the skill's `SKILL.md` and
  `references/` for agent-facing commands.
- **Tests** — fixture-backed behavior, plus declaration locks in
  `packages/no-mistakes/scripts/api.test.js` when `.d.ts` contracts change,
  plus `crates/no-mistakes/tests/docs_coverage.rs` when adding a CLI command
  or rule page. Update and run
  `crates/no-mistakes/src/main/diagnostics_args_tests.rs` for new CLI leaves.
- **Rule snapshots** — new or changed rule output commits a reviewed `.snap`
  (see Development).
- Classify each PR per [change classes](docs/development/change-classes.md).

## Agent Best Practices

### Before editing

- Use `no-mistakes` to scope structural impact before changing an existing
  file: `dependents`, `symbols --mode signature-impact`, and the appropriate
  `tests plan <framework> --changed-file <file>`. For a new file, repeat after
  creating it.
- Pass `--root` explicitly. Omit `--tsconfig` for ordinary monorepo ownership
  resolution; pass a package tsconfig only to force one resolver.
- Use `rg` after graph commands identify files when exact call lines, comments,
  or dynamic syntax matter.

### After editing

- Re-run focused impact/planning for changed files, then ask
  `impacted-checks <file...> --format json` which tests and checks cover them; CI
  runs them. Use the [checkout-built CLI](CONTRIBUTING.md#checkout-built-validation)
  and inspect warnings and fallback fields before treating an empty result as complete.
- Prefer `--format json` for parseable output and `--format paths` only for
  trusted path lists. Do not parse human output or execute untrusted command
  text.

### Before handoff

- Run `resolve-check` for changed TS/JS files, and `playwright check --json` for
  Next.js route, selector, or Playwright changes. CI runs `check`; run it with the
  [checkout-built CLI](CONTRIBUTING.md#checkout-built-validation) only for a CI finding.
- For repeated in-process queries, use the async Node/N-API API—especially
  `analyzeProject()`—to share one request-scoped analysis rather than spawning
  repeated CLI processes.

## Testing and coverage

- Before a push, run only the tests you add or change, to prove the fix; the push
  hook runs format and lint checks. Pull request CI runs everything in about 16
  minutes, and the merge queue tests the combined result.
- CI enforces [the patch gate](.github/coverage-patch.yml); run
  [coverage locally](CONTRIBUTING.md#local-patch-coverage) only for a gap.
- **Never** use `cargo llvm-cov --ignore-filename-regex`. If a file cannot meet
  the gate, refactor it (extract logic, thin the entry point); no exceptions.
