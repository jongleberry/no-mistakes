<!-- cspell:ignore execa pwsh -->

# `gh-api-argument-safety`

Checks `gh api` commands in shell scripts and GitHub Actions workflow or
composite-action `run:` blocks for unquoted shell characters (`?`, `*`, `[`,
`&`) in the path and field flags (`-f`, `-F`, `--field`, `--raw-field`)
without an explicit `-X` / `--method`.

For JavaScript/TypeScript `gh` calls and wrappers (including `promisify` and
configured wrappers), use the ESLint/Oxlint rule `no-mistakes/gh-api-argument-safety`.

## Configuration

```yaml
rules:
  - rule: gh-api-argument-safety
    scope: repository
    options:
      unanalyzable: report
```

## Options

- `methodMessage` (string, optional): custom message for missing-method
  findings.
- `shellQuotingMessage` (string, optional): custom message for unquoted shell
  character findings.
- `unanalyzable` (`report` | `advise` | `ignore`): controls reporting for
  unquoted unreadable path parts, unknown or clustered flags (such as `-iF`),
  expansions that can split into multiple arguments (such as `"$@"` or
  `"${args[@]}"`) when no valid `-X` / `--method` is given, shell syntax errors
  mentioning `gh api`, unreadable or unparsable action manifests, unrecognized
  `runs-on` runner labels (set `shell:` on the step or in `defaults.run`), and
  `gh api` calls under non-POSIX shells such as `pwsh`.

## Defaults

- Scans workflows, composite actions, and `.sh`, `.bash`, `.zsh`, `.dash`,
  `.ash`, `.ksh` files in scope. When `include` is configured, files with a
  shebang matched by `include` are also scanned.
- Follows plain command prefixes (`env`, `VAR=value`, `command`, `exec`,
  `time`), command substitutions, and pipelines. Does not follow invoked script
  paths or nested `bash -c` strings; select script files via `include`.
- Checks words written after a redirect (`gh api 2>&1 repos/x/y?a=1`) as
  arguments. Redirect targets (`2>/dev/null`, `>out.json`, `<<<"$body"`) are
  left out.
- `unanalyzable` inherits the top-level setting (default `report`).

## Effort

This rule runs at every effort level.

## Valid example

```sh
gh api "repos/owner/repo/issues?page=2"
gh api 'repos/owner/repo/issues?page=2'
gh api repos/owner/repo/issues\?page=2
gh api -X GET repos/owner/repo/issues -F page=2
gh api --input payload.json -X POST repos/owner/repo/issues
gh api graphql -f query='query { viewer { login } }'
cat <<'EOF'
gh api repos/owner/repo/issues?page=2
EOF
```

```yaml
name: ci
on: push
jobs:
  linux:
    runs-on: ubuntu-latest
    steps:
      - run: |
          gh api \
            "repos/${{ github.repository }}/issues?page=2"
```

## Counterexample

```sh
gh api repos/owner/repo/issues?page=2
gh api repos/owner/repo/issues[0]
gh api repos/owner/repo/issues -F page=2
```

```yaml
name: ci
on: push
jobs:
  linux:
    runs-on: ubuntu-latest
    steps:
      - run: |
          gh api \
            repos/owner/repo/issues?page=2
```

## Fix

- Quote the endpoint path (for example `"repos/owner/repo/issues?page=2"`) or
  escape special characters (`\?`, `\*`, `\[`, `\&`).
- Pass an explicit `-X GET` (or intended method) alongside `-f`, `-F`,
  `--field`, or `--raw-field`.

## Suppression

```sh
# no-mistakes-disable-next-line gh-api-argument-safety -- reviewed glob
gh api repos/owner/repo/issues?page=2
```

`no-mistakes-disable-line` and top-of-file `no-mistakes-disable-file` are also
supported.
