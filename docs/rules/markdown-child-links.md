# `markdown-child-links`

Requires every Markdown file matching a child glob to be linked from a
configured parent Markdown file.

## Why and when

Use this rule when a README or index must be a complete navigational inventory
for a directory of Markdown children.

## What it requires

Configured parent documents must link each matching child, including the
supported canonical HTML-list form. A group can optionally require at least one
link to the whole child file so fragment-only links do not satisfy coverage.

A nested index is a child as well as a parent. If `docs/README.md` never
mentions `docs/api/README.md`, every page below `api/` is out of reach from the
top, although each one is linked. So a parent that also matches the child glob
needs a link from another parent when a configured parent sits in a folder above
it.

A link to a folder, such as `[API](api/)`, counts for the index in it, because
that is the page a reader gets.

## Valid example

A parent list linking every matching child exactly once passes.

```md
// docs/README.md
# Docs

- [Guide](guide.md)

// docs/guide.md
# Guide
```

## Counterexample

`docs/README.md` exists and `docs/guide.md` matches the child glob, but the
README has no local link to `guide.md`.

```md
// docs/README.md
# Docs

// docs/guide.md
# Guide
```

## Related rules

[`markdown-reachability`](markdown-reachability.md) verifies a document can be
found from instruction roots; [`markdown-link-display-text`](markdown-link-display-text.md)
checks the quality of those links.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/markdown-child-links.md).
