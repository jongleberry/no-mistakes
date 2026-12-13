# `no-mistakes/no-import-only-test-files`

## Options

This rule has no options.

## Fix

Let the runner discover each test file directly, or put real assertions in the
file rather than using it as an import-only manifest.

## Suppression

The rule reports one finding on the first statement. Place a line or next-line
directive on that statement. Each example below is a separate file.

```ts
// no-mistakes-disable-file no-import-only-test-files -- explicit integration test manifest required by this runner
import "./suite.test";
```

```ts
// no-mistakes-disable-next-line no-import-only-test-files -- explicit integration test manifest required by this runner
import "./users.test";
```

```ts
import "./orders.test"; // no-mistakes-disable-line no-import-only-test-files -- explicit integration test manifest required by this runner
```
