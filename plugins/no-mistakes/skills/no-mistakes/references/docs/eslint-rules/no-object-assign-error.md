# no-object-assign-error

## Options

Enable this rule explicitly. The optional `constructors` array adds exact names to the default convention of matching names that end in `Error`. The rule checks direct construction or calls, including static namespace members, and local constants initialized directly from those expressions. It ignores a locally shadowed `Object`.

## Fix

Declare the fields on an error subclass and provide their values through the constructor.

## Suppression

```js
// no-mistakes-disable-next-line no-object-assign-error -- preserve a legacy error contract
Object.assign(new Error("Account is missing"), { accountId });
```
