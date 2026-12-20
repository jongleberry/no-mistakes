# `no-mistakes/restricted-member-reads`

## Why

A test can replace a live method safely while reading it can expose the original implementation. Plain writes and deletion are allowed. Updates, compound assignments, extraction and destructuring read the member.

An exception can pin the local import and the top-level constant that supplies a call argument or constructor option. This keeps an equal inline value or a shadowed name outside the audited call.

## Disallowed

```ts
rack.unseal();
```

## Allowed

```ts
rack.unseal = fake;
```

## Related rules

- [`forbidden-member-chains`](forbidden-member-chains.md)

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/restricted-member-reads.md)
