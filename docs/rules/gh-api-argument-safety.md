<!-- cspell:ignore execa pwsh -->

# `gh-api-argument-safety`

## Why and when

Calling `gh api` with a query string in the endpoint mixes data with URL query
syntax. Passing `-f`, `-F`, `--field`, or `--raw-field` without an explicit
`-X` / `--method` makes `gh api` silently send a `POST`. In POSIX shells and
workflow `run:` blocks, unquoted `?`, `*`, `[`, or `&` in a `gh api` path can
be globbed or split by the shell before `gh` sees it.

Use this rule to check both TypeScript/JavaScript `gh` wrappers (including
`promisify(execFile)`/`promisify(spawn)`, `execa`, imported helpers, and configured
module/export wrappers) and shell/workflow `gh api` calls in one place. For
fast single-file editor checks in ESLint and Oxlint, see
[`no-mistakes/gh-api-argument-safety`](../eslint-rules/gh-api-argument-safety.md).

## What it catches

- **Endpoint query strings (TS/JS)**: `?` inside a static string or template
  path passed as the `gh api` endpoint, including unchanged `const` arrays and
  calls through `promisify(execFile)`, `promisify(spawn)`, `execa`, same-file
  or imported forwarding helpers, and configured `wrappers`.
- **Missing explicit method (TS/JS)**: `-f`, `-F`, `--field`, or `--raw-field`
  without a valid alphabetic `-X` / `--method` (except the exact `graphql`
  endpoint).
- **Unquoted shell characters (shell scripts & workflows)**: unquoted `?`,
  `*`, `[`, or adjacent `&` in a `gh api` path, parsed with `tree-sitter-bash`
  (including multi-line backslash continuations and repository scripts invoked
  from workflow `run:` steps).
- **Unanalyzable boundaries**: unreadable/mutated arrays, dynamic endpoints,
  unknown flags before the endpoint, shell syntax errors, and `gh api` calls in
  non-POSIX workflow shells such as `pwsh` are reported through the shared
  `unanalyzable` policy rather than skipped silently.

Quoted paths, backslash-escaped characters, space-separated background runs
(`gh api path &`), `-X GET` with fields, `--input` with an explicit method,
non-`api` `gh` subcommands, and other programs stay quiet.

Enabling this rule runs workflow and shell script checks with no extra option
in addition to TypeScript/JavaScript checks.

## Valid example

```ts
import { execFile } from "node:child_process";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);
await execFileAsync("gh", ["api", "-X", "GET", "repos/owner/repo/issues", "-F", "page=2"]);
await execFileAsync("gh", ["api", "--input", "payload.json", "-X", "POST", "repos/owner/repo/issues"]);
await execFileAsync("gh", ["api", "graphql", "-f", "query=query { viewer { login } }"]);
```

```sh
gh api "repos/owner/repo/issues?page=2"
gh api repos/owner/repo/issues\?page=2
gh api -X GET repos/owner/repo/issues -F page=2
```

## Counterexample

```ts
import { execFile } from "node:child_process";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);
await execFileAsync("gh", ["api", "repos/owner/repo/issues?page=2"]);
await execFileAsync("gh", ["api", "repos/owner/repo/issues", "-F", "page=2"]);
```

```sh
gh api repos/owner/repo/issues?page=2
gh api repos/owner/repo/issues[0]
```

## Related rules

- [`no-mistakes/gh-api-argument-safety`](../eslint-rules/gh-api-argument-safety.md)
  performs single-file checks in ESLint and Oxlint.
- [`github-actions-run-command-policy`](github-actions-run-command-policy.md)
  enforces general opt-in argument policies for workflow and shell commands.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/gh-api-argument-safety.md)
