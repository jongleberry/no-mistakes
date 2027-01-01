# `no-mistakes/react-no-stale-row-close`

## Why

While a save is pending, the user can open another row and start typing.
Clearing the selected row unconditionally then discards that work. The rule
checks direct React state setters after an await in the same function,
including an enclosing block or an awaited `if` condition.

An await in the body of a `try` also covers its `finally` block and the code
after the statement. The rule skips the corresponding `catch` because a
synchronous throw can reach it before the await. An await inside `catch`
covers later statements in that handler only.

The rule follows required expressions such as an object property value,
a constructor argument or a switch discriminant. In `if (ready && await save())`,
only the true branch requires the await. With `||`, only the false branch does.
Neither condition establishes that code after the `if` follows an await.

## Disallowed

```js
import { useState } from "react";
function Inventory() {
  const [active, setActive] = useState(null);
  async function submit(key) {
    await persist(key);
    setActive(null);
  }
  return renderRows(active, submit);
}
```

## Allowed

```js
import { useState } from "react";
function Inventory() {
  const [active, setActive] = useState(null);
  async function submit(key) {
    await persist(key);
    setActive(current => current === key ? null : current);
  }
  return renderRows(active, submit);
}
```

## Related rules

[`react-no-use-promise-resolve`](react-no-use-promise-resolve.md)
