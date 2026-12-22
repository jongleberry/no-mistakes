<!-- cspell:ignore execa pwsh -->

# `gh-api-argument-safety`

Checks `gh api` argument arrays across JS/TS exec wrappers and unquoted shell
characters (`?`, `*`, `[`, `&`) in shell scripts and GitHub Actions
workflow/composite-action `run:` blocks.

## Configuration

```yaml
rules:
  - rule: gh-api-argument-safety
    scope: repository
    options:
      wrappers:
        - module: ./src/helpers/gh-exec.ts
          export: runGhApi
          argumentPosition: 1
          includesApi: false
      shellFiles:
        - scripts/**/*.sh
      unanalyzable: report
```

Note: Enabling `gh-api-argument-safety` checks workflows, composite actions, and
shell scripts in scope with no extra option. Narrow scope with `include`,
`exclude`, or `shellFiles` if you only want to check a subset of files.

## Options

- `wrappers` (array, max 64): extra module/export wrappers to inspect.
  - `module` (string, required): import specifier or repository module path.
  - `export` (string, required): exported function name or member path.
  - `argumentPosition` (integer `1..=32`, optional): one-based argument position
    of the argv array. Omit both `programPosition` and `argumentPosition` for
    exec-style `(program, args)` wrappers (`1` and `2`). Set only
    `argumentPosition` for `gh`-specific wrappers.
  - `programPosition` (integer `1..=32`, optional): one-based executable name
    position; requires `argumentPosition` and must differ from it.
  - `includesApi` (boolean, default `true`): set `false` when the wrapper
    prepends `"api"`.
- `shellFiles` (array of repo-relative globs, optional): selects standalone
  shell scripts to scan. When omitted, scans `.sh`, `.bash`, `.zsh`, `.dash`,
  `.ash`, and `.ksh` files in scope.
- `endpointMessage` (string, optional): custom message for endpoint query
  string findings.
- `methodMessage` (string, optional): custom message for missing-method
  findings.
- `shellQuotingMessage` (string, optional): custom message for unquoted shell
  character findings.
- `unanalyzable` (`report` | `advise` | `ignore`): controls reporting for
  unreadable/mutated arrays, dynamic endpoints, unknown flags, shell syntax
  errors, and `gh api` calls under non-POSIX shells such as `pwsh`.

## Defaults

- Built-in JS/TS launchers: `execFile`, `execFileSync`, `spawn`, `spawnSync`
  (`node:child_process` / `child_process`), `execa`, `execaSync`, and `default`
  (`execa`), plus `promisify` (`node:util` / `util`) wrappers and same-file or
  imported forwarding functions.
- Workflows and composite actions in scope are always scanned, along with
  repository scripts invoked from their POSIX `run:` blocks.
- `unanalyzable` inherits the top-level setting (default `report`).

## Effort

This rule runs at every effort level.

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

## Fix

- Move query parameters out of the endpoint path into `-f key=value` or
  `-F key=value` fields and add an explicit `-X GET` (or intended method).
- In shell scripts and workflow `run:` blocks, quote the endpoint path (e.g.
  `"repos/owner/repo/issues?page=2"`) or escape special characters (`\?`, `\*`,
  `\[`, `\&`).

## Suppression

```ts
// no-mistakes-disable-next-line gh-api-argument-safety -- reviewed legacy call
execFileAsync("gh", ["api", "repos/owner/repo/issues?page=2"]);
```

```sh
# no-mistakes-disable-next-line gh-api-argument-safety -- reviewed glob
gh api repos/owner/repo/issues?page=2
```

`no-mistakes-disable-line` and top-of-file `no-mistakes-disable-file` are also
supported.
