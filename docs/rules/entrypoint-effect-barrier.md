# `entrypoint-effect-barrier`

## Why and when

Enable this rule when request handlers must reach a database or another
configured effect through a small set of cache, viewer, or policy wrappers.
Import bans cannot see a direct read one helper deeper, while import
reachability cannot distinguish a wrapper's loader from an unprotected call.

## What it catches

The rule starts at exported callables and module-level registrations in each
file matched by `entrypoints` and follows resolved TypeScript/JavaScript call
edges. It reports a configured effect call reached without the path passing
through a configured barrier.
A finding names the handler callable, effect kind, effect call site, and call
path. When several handlers reach the same effect call site, the rule reports
the site once with the shortest proven handler path.

A barrier ends the path at the configured export. A handler that calls a sibling
helper directly can still reach an effect. Passing a loader to the barrier
protects that invocation, even if another caller runs the same loader directly.
Barrier selectors must resolve to repository callables so a mistyped module
or export cannot silently disable the policy.

## Valid example

These handlers import the configured barrier and effect from the application.
The examples omit the implementations of both helpers.

```ts
// src/handlers/cached.mts
import { cached } from "@app/data/cache";
import { readUser } from "@app/data/users";

export async function userHandler(id: string) {
  return cached(`user:${id}`, () => readUser(id));
}
```

`cached` is configured as a barrier, so the loader's `readUser` call is part
of the cache implementation path rather than an unprotected request read.

## Counterexample

```ts
// src/handlers/user.mts
import { readUser } from "@app/data/users";

export async function userHandler(id: string) {
  return readUser(id);
}
```

`readUser` is a configured effect and no configured barrier intervenes, so
the rule reports the handler-to-effect path.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/entrypoint-effect-barrier.md)
