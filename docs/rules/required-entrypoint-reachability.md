# `required-entrypoint-reachability`

Requires every source selected by `sourceGlobs` to be runtime-reachable from at
least one configured entrypoint.

Reachability follows runtime value edges only: static imports, runtime dynamic
imports, `require()` calls, local workspace-package imports, non-code asset imports, and named or
star re-exports. Type-only imports, type-only re-exports, and `require.resolve()` lookups do not
satisfy the rule. When set, `maxDepth` limits dependency hops from each entrypoint; a direct import
is depth 1. Omitting it allows transitive traversal at any depth.

Counterexample: a worker module matches `workers/**/*.ts`, but no configured
worker-registration entrypoint imports or re-exports it. A type-only import of
that worker also remains a violation because it emits no runtime load.

Compliant example: the registration entrypoint directly imports the worker, or
reaches it through runtime barrels, dynamic imports, `require()` calls, or local
workspace entrypoints within the configured depth.

## Why and when

Use this rule for registries, workers, plugins, and handlers where every file
matching a configured source glob must be loaded by a known runtime entrypoint.

## What it catches/requires

Each selected source requires a runtime-value path from one configured
entrypoint within `maxDepth`, using supported imports, dynamic imports,
`require`, workspace edges, assets, or re-exports. Type-only edges do not count.

## Valid example

```ts
// runtime/register-workers.ts
import "../workers/email-worker";

// workers/email-worker.ts
export const worker = true;
```

With `sourceGlobs: ["workers/**/*.ts"]`, `workers/email-worker.ts` is reachable.

## Counterexample

```ts
// runtime/register-workers.ts
import type { EmailWorker } from "../workers/email-worker";

// workers/email-worker.ts
export type EmailWorker = { run(): void };
export const worker = true;
```

The type-only import does not load the worker at runtime.

## Related rules

[`required-companion-imports`](required-companion-imports.md) checks local
companion ownership; [`strict-package-layout`](strict-package-layout.md)
checks package boundaries rather than runtime reachability.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/required-entrypoint-reachability.md).
