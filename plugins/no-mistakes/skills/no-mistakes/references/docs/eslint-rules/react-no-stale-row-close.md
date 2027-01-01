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

## Options

Opt in with `setters`, an array of regular expressions matching local setter names.
Use anchors for exact names. The default empty list checks nothing.

```json
{ "no-mistakes/react-no-stale-row-close": ["error", {"setters":["^setActive$"]}] }
```

## Fix

Use an updater that compares the current row with the saved key. A single file cannot tell whether a modal blocks row changes or the other rows are disabled. Document those exceptions with a reason.

## Suppression

```js
// no-mistakes-disable-next-line react-no-stale-row-close -- The modal prevents row changes during save
setActive(null);
```

Use `no-mistakes-disable-line` on the reported line or `no-mistakes-disable-file` before the first token for a file-wide exception.
