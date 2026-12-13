# `no-mistakes/react-no-iife-in-jsx`

## Why

Immediately invoked functions in JSX hide control flow, complicate rendering
analysis, and make components harder to review.

## Disallowed

```tsx
return <div>{(() => (enabled ? <Save /> : <Cancel />))()}</div>;
```

## Allowed

```tsx
const action = enabled ? <Save /> : <Cancel />;
return <div>{action}</div>;
```

## Limits

`(function () {}).call(null)`, `.apply`, `["call"]`, a comma callee, and an optional call are the same inline invocation. A computed identifier key is not. `as`, `satisfies`, and a type-argument instantiation around the function expression do not hide the invocation.

A function imported from another file is not an inline function expression:

```tsx
import { renderLabel } from "./labels";
return <div>{renderLabel()}</div>;
```

## Related rules

- [`react-no-nullish-react-node`](react-no-nullish-react-node.md) keeps JSX
  fallback behavior explicit.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/react-no-iife-in-jsx.md)
