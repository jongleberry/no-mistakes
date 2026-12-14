## Why

Keep the original value.

## Disallowed

```ts
const value = current();
```

## Allowed

```js
const value = original();
```

## Options

This rule has no options.

## Fix

Use the original value.

## Suppression

See below.

## Related rules

```ts
// eslint-disable-next-line sample
const value = current();
```
