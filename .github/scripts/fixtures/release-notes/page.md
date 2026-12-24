# Unreleased changes

## Breaking

### `widget-check` exits 1 for a missing widget

It exited 0 before. See the [rule](rules/widget-check.md) and the
[saved example](../test-cases/rules/widget-check/fixture).

## Migration notes

- `gadget-limit` follows aliases. Read [what it reports](#migration-notes).

- `gadget-limit` baselines need [a refresh][steps]. The
  [upstream page](https://example.com/gadgets) is unchanged.

[steps]: rules/gadget-limit.md#upgrading
