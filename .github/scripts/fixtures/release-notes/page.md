# Unreleased changes

## Breaking

### `widget-check` exits 1 for a missing widget

It exited 0 before. See the [rule](rules/widget-check.md) and the
[saved example](../test-cases/rules/widget-check/fixture).

## New options

- `widget-check` takes a new `retries` option:

  ```yaml
  retries: 2
  ```

## Migration notes

- `gadget-limit` baselines need [a refresh][steps]. The
  [upstream page](https://example.com/gadgets) is unchanged.

[steps]: rules/gadget-limit.md#upgrading

### Gadget aliases

- `gadget-limit` follows aliases. Read [what it reports](#migration-notes).
