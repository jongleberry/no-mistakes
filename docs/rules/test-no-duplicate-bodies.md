# `test-no-duplicate-bodies`

Reports repeated JavaScript and TypeScript test bodies within the configured
scope.

## Why and when

Two different titles can give the impression that a suite covers two
behaviors even when both tests run the same code.

## What it catches

The rule compares inline `it` and `test` callback bodies within and across
files. It ignores titles, comments, formatting whitespace, and optional
statement-ending semicolons. It also compares siblings in the same `describe`
or `test.describe`, including Node’s `suite` alias, for strict prefixes of complete statements. Each finding lists the tests and their source locations.

## Configuration

Set a rule-level `include` to the JavaScript and TypeScript test files you
want to compare. Use `exclude` to omit individual files or directories.

## Counterexample

```ts
// tests/tickets.test.ts
test("lists open tickets", () => {
  expect(listTickets("open")).toHaveLength(2);
});
test("lists closed tickets", () => {
  expect(listTickets("open")).toHaveLength(2);
});
```

## Valid example

```ts
// tests/tickets.test.ts
test("lists open tickets", () => {
  expect(listTickets("open")).toHaveLength(2);
});
test("lists closed tickets", () => {
  expect(listTickets("closed")).toHaveLength(2);
});
```

Differences in literal arguments are significant. The rule compares source
bodies and has no knowledge of test setup or runtime state.

## Exceptions

Intentional repetitions can be excluded at the test registration or for the
whole file. See [checking and suppressing findings](../configuration/suppressions.md).
