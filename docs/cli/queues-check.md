# `no-mistakes queues check`

Queue checks reveal mismatches between producers and workers and violations of
job policy. Advisory results distinguish potential risks from failing checks.
Non-empty human output leads with blocking findings, groups repeated advisory
explanations with their locations, and ends with a count summary. A capped
location group names the same invocation rerun with `--format json` as the
complete list; structured output keeps one entry per finding.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-check.md)

## Overlapping ordering keys

The `single-flight-ordering` finding names two enqueue locations and their
ordering keys when both jobs directly invoke the same declared sweep.
For example, a daily cleanup and a retention job in glide-mq can each have
concurrency one and still overlap under keys `cleanup` and `retention`. Sharing
a single key removes that conflict only within the same queue. A dynamic key
counts only when its fixed text proves it cannot coincide with the other key;
ambiguous templates, queues proven to be BullMQ, and retry overlap remain
outside this check.

## Queue globs that match nothing

A glob that matches no file is usually a typo, and it silently changes what the
queue analysis reads. `queues check` and `check` report it as `empty-glob`, also
when another glob of its side matches. A side whose globs match no TypeScript or
JavaScript file is not narrowed for these languages, so the typo hides no other
finding. Other languages have no sites on that side.
The finding means that the glob matches no visible
file. Files of any language count, and `--filter`
has no effect on this finding. A glob that matches only built-in skipped
directories counts as non-empty. So does a glob that matches only files no queue
analysis reads, such as a leftover `package.json` or README. The batched
`queueCheck` and `queues` reports give the same finding as the separate calls.
