# `no-mistakes/restricted-factory-usage`

## Why

Ownership concentrates resource creation in one module. A reference alone creates nothing. Calling, constructing or forwarding the factory through an export lets other files bypass that boundary.

A loop over a literal array can call a factory assigned on a previous iteration. The rule skips that second pass when a directly invoked synchronous function throws on a straight-line path in an expression statement or variable initializer. An unknown call or a conditional throw still leaves another iteration possible.

TypeScript import assignments can expose the same factories as namespace imports. Exporting a container also exposes its factories, including properties added by a spread or assignment. Spreading or wholesale exporting a `require()`, namespace import, or `await import()` result supplies the module's exported keys. A later property or statically known spread key can replace one of those keys. An object rest binding keeps the module minus the statically named keys destructured beside it.

## Disallowed

```ts
import { loom } from "weaving";
loom();
export const api = { ...require("weaving") };
```

## Allowed

```ts
import { loom } from "weaving";
const reference = loom;
const replacement = { loom: () => {} };
export const api = { ...require("weaving"), loom: () => {}, default: null };
export const replaced = { loom, ...replacement };
const { loom: omitted, default: load, ...rest } = require("weaving");
export const restApi = rest;
```

## Related rules

- [`restricted-api-usage`](restricted-api-usage.md)

## Options

Each entry in `targets` matches one exact module `source`, exported `factories` (including `default` for a callable default), and exact `owners` paths relative to the linter working directory. Default and namespace receivers can expose named factories. TypeScript external import assignments act as namespace imports. A spread or whole export of a `require()`, namespace import, or `await import()` result exposes the whole module. An object rest binding omits the statically named keys destructured beside it. Local tracing follows static module templates, loader aliases, exported object properties and spreads, static aliases, destructuring, possible branch writes, wrapper returns, literal containers, proxies and bound functions. It skips unresolved paths and does not inspect other files. Set `message` to customize the diagnostic.

```json
{
  "no-mistakes/restricted-factory-usage": [
    "error",
    {
      "targets": [
        {
          "source": "weaving",
          "factories": [
            "loom",
            "default"
          ],
          "owners": [
            "studio.ts"
          ]
        }
      ]
    }
  ]
}
```

## Fix

Move creation to an owner and expose the resulting object.

## Suppression

Use `no-mistakes-disable-file`, `no-mistakes-disable-line` or `no-mistakes-disable-next-line`.

```ts
import { loom } from "weaving";
// no-mistakes-disable-next-line restricted-factory-usage -- isolated demonstration
loom();
```
