# `no-mistakes check`

Repository checks surface policy violations across files. A finding identifies
the rule and affected source. Advisory findings and incomplete analysis remain
distinguishable from confirmed violations. Non-empty human output leads with
blocking findings, groups repeated advisory explanations with their locations,
and ends with a count summary. Structured output keeps every finding and
advisory as a separate entry.

A JSON Lines baseline keeps each allowance on its own line so reviewers
can see which sites changed.

`--base <ref>` compares a shrink-only allow list with the config at the
merge base of that ref and HEAD. A missing base, a base config that
cannot be read, or an application that sets the option outside the loaded
file fails the run before any findings. The last error names that file.

PostgreSQL checks retain findings backed by matching migrations when a
saved catalog is missing. A warning identifies the missing path.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md)
