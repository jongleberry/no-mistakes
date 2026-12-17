# `no-mistakes check`

Repository checks surface policy violations across files. A finding identifies
the rule and affected source. Advisory findings and incomplete analysis remain
distinguishable from confirmed violations.

A JSON Lines baseline keeps each allowance on its own line so reviewers
can see which sites changed.

`--base <ref>` compares a shrink-only allow list with the config at the
merge base of that ref and HEAD. A missing base, or a base config that
cannot be read, fails the run before any findings.

PostgreSQL checks retain findings backed by matching migrations when a
saved catalog is missing. A warning identifies the missing path.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md)
