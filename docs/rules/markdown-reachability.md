# `markdown-reachability`

Enforces a small, explicit documentation-discovery graph: configured Markdown
targets must be reachable from an instruction root. The default allowed paths
are a direct link from `CLAUDE.md`, or one `README.md` intermediary:
`CLAUDE.md -> README.md -> doc`.

## Why and when

Use this rule when agent and developer documentation must be discoverable from
a small, deliberate instruction graph rather than only exist on disk.

## What it requires

Each selected Markdown target must be reachable through configured root and
index filenames within the permitted link depth; escaping and external links do
not satisfy that requirement.

## Valid example

A root `CLAUDE.md` directly linking a document, or linking its containing
`README.md` which links that document, passes with the default depth of two.

Counterexample: `CLAUDE.md -> overview.md -> detail.md`. The intermediary is
not a configured `README.md`, so `detail.md` is not discoverable under this
rule.

Only tracked local `.md` link destinations count. Query strings and fragments
are ignored while resolving a link; external, fragment-only, and escaping links
do not count. Inline and reference links are supported. Directories are never
implicitly resolved to `README.md`.

For a staged rollout, `baselineFile` may name a tracked JSON object mapping a
path to `{ "state": "depth", "depth": N }` or
`{ "state": "unreachable" }`. Entries must exactly match current violations;
resolved, changed, malformed, and deleted entries fail as stale.

## Counterexample

```md
# Orphan
```

## Related rules

[`markdown-child-links`](markdown-child-links.md) enforces complete indexes,
and [`markdown-link-display-text`](markdown-link-display-text.md) keeps their
labels aligned with targets.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/markdown-reachability.md).
