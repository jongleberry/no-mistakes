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
Option arguments are never evaluated, and dynamically constructed
executable/subcommand words are not interpreted.

Shell files (including scripts without an extension whose shebang runs a POSIX shell or `fish`,
such as `#!/usr/bin/bash`, `#!/usr/bin/env -S bash -e`, or `env` with `-u`,
`-C`, or `-a`) and POSIX `run` steps are read as commands, so a write is found
after `&&`, `;` or `|` and behind a launcher such as `sudo`, while help text
that only mentions the command passes: a quoted argument, a comment, an `echo`
or a here-document. Quoted text is still read where a shell runs it, such as
`bash -c`, `eval` or a here-document fed to a shell. Command-running words
such as `ssh`, `su -c`, `eval`, and `git submodule foreach` are recognized at
any position in a simple command, so an unlisted launcher cannot hide them;
positions plainly passed as data to a printer, interpreter, or shell invocation
are not read as commands. The point is to report what would change the
identity, not what tells a person how to change it.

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

## Related rules

[`shellcheck-runner`](shellcheck-runner.md) checks shell correctness but not
repository identity policy.

Bans scripts that mutate git user identity.

Counterexample: `git config user.email bot@example.com` in setup scripts.

Unused `conditionallyAllowedWorkflows` entries produce `unused-allow-entry` advisories by default
when the complete relevant file scope was successfully checked. Remove stale
entries. Every overlapping exception that suppresses a raw finding is used;
matching text that would not violate the rule does not use an exception.
Partial scopes and failed reads or parses do not prove an entry stale.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/no-git-identity-mutation.md).
