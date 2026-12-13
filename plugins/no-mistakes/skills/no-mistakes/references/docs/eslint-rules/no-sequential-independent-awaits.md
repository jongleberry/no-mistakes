# no-sequential-independent-awaits

## Options

Enable this rule explicitly. The optional integer `minRun` defaults to `3` and accepts values of at least `2`. It counts bare awaits, single variable declarations initialized by an await, and direct assignments to local bindings. A different statement form or a write inside an await operand ends a run. The rule leaves a run alone if a statement uses an earlier result binding or a non-leading await has a conditional or short-circuit expression.

## Fix

Use `Promise.all` when the operations can safely run concurrently. Use a helper or one query when the underlying operation supports batching. Check any ordering requirements that depend on side effects, since this rule only checks local bindings.

## Suppression

Put the directive on the first statement of the run.

```js
async function prepare() {
  // no-mistakes-disable-next-line no-sequential-independent-awaits -- each step changes shared state
  await openSession();
  await configureSession();
  await persistSession();
}
```
