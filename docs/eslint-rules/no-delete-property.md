# `no-mistakes/no-delete-property`

## Why

Deleting a property changes object shape in place and makes data flow harder to
trace than an explicit immutable omission or nullable value.

## Disallowed

```ts
delete user.token;
```

## Allowed

```ts
const { token: _token, ...publicUser } = user;
const clearedUser = { ...user, token: null };
```

## Limits

Every property deletion is checked directly, including aliases, static string
or expression-free template keys, optional members, `satisfies` and instantiation
wrappers around the operand, and dynamic keys:
`delete rows[key]` is a property deletion regardless of the key's value.
The rule does not infer deletion inside called functions: `remove.call(null,
rows)` and an imported `remove(rows)` do not prove a deletion from this file.

## Related rules

- [`no-object-mutation`](no-object-mutation.md) reports other shared-object writes.
- [`ts-preserve-null-option-defaults`](ts-preserve-null-option-defaults.md)
  preserves explicit null semantics.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-delete-property.md)
