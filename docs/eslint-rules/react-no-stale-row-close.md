# `no-mistakes/react-no-stale-row-close`

## Why

While a save is pending, the user can open another row and start typing.
Clearing the selected row unconditionally then discards that work. The rule
checks direct React state setters after an await in the same function,
including an enclosing block or an awaited `if` condition.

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
