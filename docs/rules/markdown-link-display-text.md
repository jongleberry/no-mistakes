# `markdown-link-display-text`

Requires local Markdown link text to match the linked file basename when the
visible label looks like a Markdown filename.

## Why and when

Use this rule when Markdown link labels should remain searchable, accurate file
names instead of stale filenames.

## What it catches

It reports local Markdown links whose display text looks like a filename (it
ends with a configured extension and has no whitespace or slashes) but does not
match the target basename. Links in nested lists count at any indentation; a
link inside a code block does not.

## Valid example

`[feature-parity.md](feature-parity.md)` passes because its visible label names
the destination. Descriptive prose such as `[Why](why.md)` is ignored.

```md
[feature-parity.md](feature-parity.md)
```

## Counterexample

`[SOURCE-STORIES.md](news-story-clusters.md)` points to a different basename
than the visible filename-style link text.

```md
[SOURCE-STORIES.md](news-story-clusters.md)
```

## Related rules

[`markdown-child-links`](markdown-child-links.md) requires missing links;
[`markdown-reachability`](markdown-reachability.md) validates their graph.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/markdown-link-display-text.md).
