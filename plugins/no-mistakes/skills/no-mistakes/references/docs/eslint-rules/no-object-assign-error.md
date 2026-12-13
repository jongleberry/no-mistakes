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

## Options

Enable this rule explicitly. The optional `constructors` array adds exact names to the default convention of matching names that end in `Error`. The rule checks direct construction or calls, including static namespace members, and local constants initialized directly from those expressions. It ignores a locally shadowed `Object`.

## Fix

Declare the fields on an error subclass and provide their values through the constructor.

## Suppression

```js
// no-mistakes-disable-next-line no-object-assign-error -- preserve a legacy error contract
Object.assign(new Error("Account is missing"), { accountId });
```

## Related rules

- [no-object-mutation](no-object-mutation.md)
