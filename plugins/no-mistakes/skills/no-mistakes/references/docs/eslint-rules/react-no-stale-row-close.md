# `no-mistakes/react-no-stale-row-close`

## Why

While a save is pending, the user can open another row and start typing.
Clearing the selected row unconditionally then discards that work. The rule
checks direct React state setters after an await in the same function,
including an enclosing block or an awaited `if` condition.

A required await in a `try` covers its `finally` block, including
`return await save()` and `throw await failure()`. An earlier exit can bypass
the await. On normal completion the rule also follows the enclosing statement.
The rule skips the corresponding `catch` because a
synchronous throw can reach it before the await. An await inside `catch`
covers later statements in that handler only.

The rule follows required expressions such as an object property value,
a constructor argument or a switch discriminant. In `if (ready && await save())`,
only the true branch requires the await. With `||`, only the false branch does.
Neither condition establishes that code after the `if` follows an await.

The first loop test, a `for` initializer and the source of a `for...in` or
`for...of` loop run even if the loop has no iterations. A `for await...of`
loop waits for the first result even for an empty stream. A `do...while`
body runs once, but a jump can skip an await. Other loop bodies and updates
can be skipped entirely.

Computed class keys, JSX expressions and required destructuring targets run
as part of evaluating the surrounding statement. Destructuring defaults run
only for missing or undefined values. Instance field initializers run later,
when an instance is created. The rule uses local syntax and does not model
every exceptional path or combine separate conditional branches.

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
