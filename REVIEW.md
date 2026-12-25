# Review guidance

no-mistakes is a dev tool, it only runs in CI and in development; it does not run in productions or deployments.

Read [AGENTS.md](AGENTS.md) for the rules every change follows. This page
calibrates severity.

## Threat model

- Input is the developer's own checkout and config. Slow or huge input from
  that checkout (deep nesting, pathological regexes in repo files, very large
  files) is a performance finding, not a security one, unless it aborts the
  whole run on a file the language's compiler accepts.
- There is no server, no multi-tenant data, and no production secret.
  Production hardening (rate limits, auth, request validation) does not apply.
- Security still applies to the supply chain: `.github/workflows/*`, the
  release and publish steps, `packages/no-mistakes` (published to npm and run
  in consumers' CI), and anything that executes text from a scanned repository
  or a PR (shell interpolation, `eval`, workflow expressions on PR input).

## Public surface

Only the CLI and the N-API package (`packages/no-mistakes`, including its
`.d.ts`) are public. Workspace Rust crates are published only so
`no-mistakes` can be, pin each other exactly, and are internal: changing a
crate's structs or functions is not breaking. See
[change classes](docs/development/change-classes.md).

## Release notes

Every pull request but a bot's has a "## Release note" section in its
description, "None." when users do not notice the change
([form](CONTRIBUTING.md#release-notes)). The GitHub release is written from those
sections. The repository holds no release-note files, so a missing entry in
`docs/release-notes.md` is not a finding.

## What blocks a merge

- A wrong answer: a false finding on code the rule should accept, or a silent
  pass on a definite violation. An input a `check` rule cannot prove belongs in
  `unanalyzable`, never as an ordinary finding and never as clean. A test plan
  that drops a test it cannot prove unrelated is wrong, and so is a graph that
  makes up a link or misses a real one without saying what it could not read
  ([why](docs/why.md#test-plans-graphs-and-checks)).
- Nondeterministic output across runs or `--jobs` values.
- A broken AGENTS.md rule: inline test fixtures, files over the line limit, a
  public capability missing its N-API binding, types, docs, or fixtures,
  persisted caches, or a hand-written parser where a library exists.
- A change to existing CLI or N-API report fields that the PR does not call
  out as intended.

## What does not block

- A dynamic or unusual code shape a `check` rule reports as `unanalyzable`, or
  an ESLint rule stays quiet on. The fix is to rewrite the analyzed code, not to deepen the
  analyzer ([why](docs/why.md)). Do not ask for more value tracing.
- The opt-in `openai-no-chat-completions` ESLint rule is deliberately
  limited. Do not request deeper alias, destructuring, or provenance tracing
  for it.
- Style, naming, and optional refactors: mark them as nits.
