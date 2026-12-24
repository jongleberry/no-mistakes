<!-- cspell:ignore execa pwsh -->

# `gh-api-argument-safety`

## Why and when

In POSIX shells and GitHub Actions workflow `run:` blocks, unquoted `?`, `*`,
`[`, or `&` in a `gh api` path can be globbed or split by the shell before `gh`
sees it. Passing `-f`, `-F`, `--field`, or `--raw-field` without an explicit
`-X` / `--method` makes `gh api` silently send a `POST`.

Use this rule in `no-mistakes check` to check shell scripts selected by
`include` (or shell file extensions) and workflow/composite-action `run:`
blocks. For JavaScript/TypeScript `gh` calls and wrappers (including
`promisify(execFile)`/`promisify(spawn)`, `execa`, and configured wrappers), see
[`no-mistakes/gh-api-argument-safety`](../eslint-rules/gh-api-argument-safety.md).

## What it catches

- **Unquoted shell characters**: unquoted `?`, `*`, `[`, or adjacent `&` in a
  `gh api` path, parsed with `tree-sitter-bash` (including multi-line backslash
  continuations, plain command prefixes `env`, `VAR=value`, `command`, `exec`,
  and `time`, command substitutions, and pipelines).
- **Arguments after a redirect**: Bash gives a redirect one word and passes the
  words after it to the command, so `gh api >out.json repos/x/y?a=1` and
  `gh api "repos/x/y" 2>/dev/null -f name=foo` are checked like any other call.
  The redirect target itself is not an argument. An adjacent `&` is also
  reported when the call ends a list, as in `true && gh api path&per_page=1`.
- **Missing explicit method**: `-f`, `-F`, `--field`, or `--raw-field` without
  a valid alphabetic `-X` / `--method` (except the exact `graphql` endpoint).
- **Unanalyzable boundaries**: unreadable unquoted path parts, unknown or
  clustered flags (such as `-iF`), expansions that can split into multiple
  arguments (such as `"$@"` or `"${args[@]}"`) when no valid `-X` / `--method`
  is given, syntax errors in scripts mentioning `gh api`, unreadable or
  unparsable action manifests, unrecognized `runs-on` runner labels (set
  `shell:` on the step or in `defaults.run`), and `gh api` calls in non-POSIX
  workflow shells such as `pwsh` follow the shared `unanalyzable` policy rather
  than skipping silently.

Quoted paths (including quoted dynamic strings like `"$ENDPOINT"` alone or
with recognized flags such as `--jq .name`), backslash-escaped characters,
heredoc bodies that only mention `gh api`, space-separated background runs
(`gh api path &`), `-X GET` with fields, `--input` with an explicit method,
`gh api graphql -f ...`, non-`api` `gh` subcommands, and other programs stay
quiet.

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

## Related rules

- [`no-mistakes/gh-api-argument-safety`](../eslint-rules/gh-api-argument-safety.md)
  checks JavaScript/TypeScript `gh` calls and wrappers in ESLint and Oxlint.
- [`github-actions-run-command-policy`](github-actions-run-command-policy.md)
  enforces general opt-in argument policies for workflow and shell commands.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/gh-api-argument-safety.md)
