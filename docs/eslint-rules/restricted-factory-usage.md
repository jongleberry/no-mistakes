# `no-mistakes/restricted-factory-usage`

## Why

Ownership concentrates resource creation in one module. A reference alone creates nothing. Calling, constructing or forwarding the factory through an export lets other files bypass that boundary.

A loop over a literal array can call a factory assigned on a previous iteration. The rule skips that second pass when a directly invoked synchronous function throws on a straight-line path in an expression statement or variable initializer. An unknown call or a conditional throw still leaves another iteration possible.

## Disallowed

```ts
import { loom } from "weaving";
loom();
```

## Allowed

```ts
import { loom } from "weaving";
const reference = loom;
```

## Related rules

- [`restricted-api-usage`](restricted-api-usage.md)

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/restricted-factory-usage.md)
