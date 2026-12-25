---
section: breaking
---

### Six rules report what they cannot judge through `unanalyzable`

One input that passed without a word now fails `check` under the default
`unanalyzable: report`:

- [`csharp-no-async-void-delegate`](../rules/csharp-no-async-void-delegate.md): a
  selected file that cannot be read. Restore read access, or add it to `allow`.

Five rules now obey `unanalyzable` where they failed under every value. With
`advise` or `ignore`, set on the rule or for the repository, these no longer
fail `check`:

- [`declared-payload-compatibility`](../rules/declared-payload-compatibility.md):
  a schema form it cannot compare, at either effort. This includes an invalid
  value of a keyword it does not read, such as `maxLength`.
- [`forbidden-calls`](../rules/forbidden-calls.md): an unknown call or unknown
  argument.
- [`nextjs-redirect-destinations`](../rules/nextjs-redirect-destinations.md):
  incomplete extraction and an unresolved delegated config, at `max` effort.
- [`postgres-sql-fragment-escape`](../rules/postgres-sql-fragment-escape.md):
  `incomplete` entries, such as an unresolved import.
- [`workflow-topology-policy`](../rules/workflow-topology-policy.md): a workflow
  that cannot be parsed, with `forbidReusableWorkflowConcurrency`.

`declared-payload-compatibility` also loads both documents before it judges
either schema, so a broken consumer is reported before an unsupported producer.

Two kinds of project can pass today and fail after the upgrade:

- **`forbidden-calls`** can report a different selector. When one selector matches
  a call only if an unknown argument has some value, and a later one certainly
  matches it, the finding now names the later one. With `baselineRatchet`, the
  old row turns stale and the new finding is missing from the baseline, so
  `check` exits 1. Run `no-mistakes check --write-baseline --allow-growth` and
  commit the result.
- **Projects with `unanalyzable: ignore`** now drop findings that the rules
  above kept. With `baselineRatchet`, a saved row for such a finding turns stale
  and `check` exits 1: run `no-mistakes check --write-baseline` and commit the
  result. With `reportUnusedDisableDirectives: report`, a disable comment for
  such a finding now suppresses nothing and `check` exits 1: remove the comment.

Under `advise`, a finding that moves to the advisories still fails a
`baselineRatchet` that has no row for it. Record it with
`--write-baseline --allow-growth`.
