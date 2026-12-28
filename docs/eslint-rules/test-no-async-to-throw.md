# `test-no-async-to-throw`

## Why

A helper parameter can declare a method such as `flush(): Promise<number>` inline. A synchronous throw assertion misses a rejection from that method, including when the assertion uses `.not`.

A synchronous throw matcher stops observing the callback when it returns.
An async function returns a promise even when it throws before its first
await. A negative assertion can therefore pass while a rejection goes unhandled.

Bun observes a rejection returned by a callback passed to `toThrow`. With `expect` from
`bun:test`, the rule leaves that callback alone and reports a promise passed directly,
such as `expect(redraw()).toThrow()` when `redraw` is async.

## Disallowed

```ts
import { expect } from "vitest";

async function redraw() {
  throw new Error("missing tile");
}
expect(() => redraw()).not.toThrow();
expect(redraw).toThrow();
expect(redraw).not.toThrowError();
```

## Allowed

```ts
await expect(redraw()).rejects.toThrow();
expect(() => JSON.parse("{")).toThrow();
```

A project with many async exports, imported through many specifiers, can
identify them by pattern. A pattern entry needs both a source and a name, so
one broad pattern cannot cover everything by accident.

This opt-in check recognizes local async functions and explicitly identified
module exports, including renamed imports and namespace members. It considers
direct calls and simple callbacks with a single call or return. It skips
unknown operations and leaves synchronous validation and promise matchers alone.
Both positive and negated `toThrowError` count when `expect` comes from Vitest.
Negative numbers and arrays of simple literals are safe to evaluate. Array
spreads can run an iterator, so the rule skips them.
A synchronous wrapper with complex arguments such as a nested call can throw
while computing those arguments, so the rule skips it.

Some projects reserve names for async operations even on injected objects. In those projects the rule can also flag a synchronous assertion around a reserved call with complex arguments. This catches rejections that a test might otherwise miss when building the payload separately matters.

## Related rules

- [`test-no-unfailable-assertion`](test-no-unfailable-assertion.md)
