# `no-git-identity-mutation`

## Why and when

Use this rule when repository automation must not silently replace the user's
Git identity, which can misattribute commits and leak bot configuration across
jobs.

## What it catches

It catches `git config` commands that write `user.name` or `user.email` in
selected scripts; read-only identity queries remain allowed. Literal global
options before `config` (for example `git -C . config` or
`git --git-dir=.git config`) and single/double quotes around `git` or `config`
are covered too, including a whole quoted `--git-dir=.git` option. Short
options use separate arguments, such as `-C .` or `-c color.ui=false`.
Option arguments may be any shell word and are never evaluated. Dynamically
constructed executable/subcommand words are not interpreted.

### How text is read

Shell files (including scripts without an extension whose shebang runs a POSIX shell or `fish`,
such as `#!/usr/bin/bash`, `#!/usr/bin/env -S bash -e`, or `env` with `-u`,
`-C`, or `-a`) and the `run` steps of workflows and composite actions are parsed
with a Bash grammar. A write is any command, other than `echo` and `printf`,
that has a separate `git` word followed by the `config` write.

- Reported: commands after `&&`, `||`, `;` or `|`, inside `$(…)`, backticks,
  functions and arrays, behind `sudo`, `xargs` or a retry helper, and the
  text given to `sh`/`bash -c`, `eval`, `trap`, `su`/`runuser`/`flock`/`script
  -c`, `ssh`, `vagrant ssh -c` and `git submodule foreach`. Those command-running
  words are recognized at any position in a simple command, so an unlisted
  launcher cannot hide them. A here-document, here-string or `echo` output fed
  to a shell is read too: a shell with no script file (`bash -s`, not
  `bash file.sh`), `su`, `sudo -i` or `sudo -s` without a command, and an
  `ssh` host or a remote command that does one of these.
- Not reported: comments, `echo`/`printf` arguments, positions plainly passed
  as data to an interpreter or shell invocation, quoted arguments of any other
  command (`die "Run: git config …"`), string assignments, and here-documents
  that no shell reads, even one written to a script file.
- Matched as text, as before: `pwsh`, `cmd`, `python` and custom-shell steps,
  steps on a Windows runner without `shell:`, YAML outside `run`, and any
  script the grammar cannot parse. When only a nested script, such as a `-c`
  argument, cannot be parsed, that text alone is matched and the rest of the
  file is still read. In matched text only a line that starts with
  `#`, `echo` or `printf` is skipped.

The array and helper forms (`['git', 'config', …]`, `git('config', …)`) are
reported everywhere except in comments and `echo`/`printf` arguments.

## Options and defaults

The only rule-local options are `excludePaths` and
`conditionallyAllowedWorkflows`; both default to empty lists. `excludePaths`
skips matching files entirely. `conditionallyAllowedWorkflows` permits an
otherwise matching workflow only when its contents satisfy the managed-runner
condition. Generic rule `include`/`exclude` filters are separate from these
rule-local exceptions. Config loading rejects malformed globs in either list.

## Valid example

`git config user.email` without a value reads identity and passes; configuring
identity outside the repository script also passes.

```sh
git status
```

## Counterexample

```sh
git config user.email ci@example.com
```

## Analysis

### Effort

- Runs at `max` only. Configuring `effort: low` (on the rule, or as a repository or CLI default) is not an error: `check` records the warning `requested effort low; effective effort max because this rule has no low implementation` and runs the rule at `max`.

### Unanalyzable inputs

Nothing this rule cannot prove is treated as clean, and it has no such inputs.

- This rule has no unanalyzable inputs: it judges literal identity-changing commands in scripts and workflows. Nothing is routed through `options.unanalyzable`.

## Suppression

Use a line directive for an exceptional command or a file directive only for a
dedicated setup script; prefer moving the mutation out.

## Related rules

[`shellcheck-runner`](shellcheck-runner.md) checks shell correctness but not
repository identity policy.

Bans scripts that mutate git user identity.

```yaml
rules:
  - rule: no-git-identity-mutation
    scope: repository
```

Counterexample: `git config user.email bot@example.com` in setup scripts.

## Fix

Read git identity when needed, but configure identity outside repository
scripts.

Unused `conditionallyAllowedWorkflows` entries produce `unused-allow-entry` advisories by default
when the complete relevant file scope was successfully checked. Remove stale
entries. Every overlapping exception that suppresses a raw finding is used;
matching text that would not violate the rule does not use an exception.
Partial scopes and failed reads or parses do not prove an entry stale.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

With `reportUnusedAllowEntries: report` or `advise`, literal `conditionallyAllowedWorkflows` paths also
produce `unused-allow-entry` when the literal path is absent from both the
request inventory and disk, within the application's configured scope. Remove
the entry or fix its path. Existing excluded or ignored files and empty glob
matches stay silent; narrowed runs do not audit paths outside their scope.
See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

## Invalid UTF-8

Invalid UTF-8 is decoded lossily and scanned, so a violation next to a stray byte is still reported. A file that cannot be read for any other reason is skipped and produces no finding.
