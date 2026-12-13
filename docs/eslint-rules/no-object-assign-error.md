# no-object-assign-error

## Why

Ad hoc properties on errors hide the shape that callers can inspect. An error subclass makes those fields explicit and gives consumers a stable type to narrow to.

## Disallowed

```ts
const error = new Error("Account is missing");
Object.assign(error, { accountId });
```

## Allowed

```ts
class MissingAccountError extends Error {
  constructor(readonly accountId: string) {
    super("Account is missing");
  }
}
throw new MissingAccountError(accountId);
```

## Related rules

- [no-object-mutation](no-object-mutation.md)

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-object-assign-error.md)
