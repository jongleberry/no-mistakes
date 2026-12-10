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
or `test.describe` for strict prefixes of complete statements. Each finding lists the tests and their source locations.

## Counterexample

```ts
test("lists open tickets", () => {
  expect(listTickets("open")).toHaveLength(2);
});
test("lists closed tickets", () => {
  expect(listTickets("open")).toHaveLength(2);
});
```

## Valid example

```ts
test("lists open tickets", () => {
  expect(listTickets("open")).toHaveLength(2);
});
test("lists closed tickets", () => {
  expect(listTickets("closed")).toHaveLength(2);
});
```

Differences in literal arguments are significant. The rule compares source
bodies and has no knowledge of test setup or runtime state.

## Suppression

Use `no-mistakes-disable-line test-no-duplicate-bodies` or
`no-mistakes-disable-next-line test-no-duplicate-bodies` at the test
registration. Use `no-mistakes-disable-file test-no-duplicate-bodies` to
exclude every registration in a file. Suppression reports show the excluded
test and one matching registration. See [suppression directives](../configuration/suppressions.md).
