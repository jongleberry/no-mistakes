# `no-mistakes queues check`

Queue checks reveal mismatches between producers and workers and violations of
job policy. Advisory results distinguish potential risks from failing checks.
Non-empty human output leads with blocking findings, groups repeated advisory
explanations with their locations, and ends with a count summary. A capped
location group names the same invocation rerun with `--format json` as the
complete list; structured output keeps one entry per finding.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-check.md)
