# no-consecutive-unbatched-reads

## Why

Adjacent independent awaited reads add round trips. Configure the client's read contract explicitly and batch the complete key set. This opt-in rule has no client or method defaults and is excluded from presets.

## Disallowed

```ts
import { cache as client } from "@app/cache";
const first = await client.get("a");
const second = await client.ttl("b");
const third = Number(await client.ttl("c"));
const fourth = JSON.parse((await client.get("d")) ?? "{}");
```

## Allowed

```ts
import { cache as client } from "@app/cache";
const first = await client.get("a");
const second = await client.get(first.nextKey);
const values = await Promise.all([client.get("a"), client.ttl("b")]);

async function conditionalReads(enabled: boolean, cached: unknown) {
  enabled && (await client.get("a"));
  cached || (await client.get("b"));
  cached ?? (await client.get("c"));
  enabled ? await client.get("d") : await client.get("e");
  if (enabled) await client.get("f");
}
```

## Related rules

- [require-top-level-registration](require-top-level-registration.md)

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-consecutive-unbatched-reads.md)
