# `test-no-duplicate-bodies`

Enable `test-no-duplicate-bodies` in `.no-mistakes.yml` and run
`no-mistakes check --root <root> --format json`.

```yaml
rules:
  - rule: test-no-duplicate-bodies
    scope: repository
    include:
      - "tests/**/*.{test,spec}.ts"
```

## Options and defaults

Use `include` and `exclude` to define the test files to compare. By
default, an empty `include` selects JavaScript and TypeScript files named
`*.test.*`, `*.spec.*`, or under `__tests__/` in the selected scope.
The rule recognizes globals and direct named imports from Vitest, Playwright,
`@jest/globals`, and `node:test`, plus the default `node:test` import. Indirect callbacks and parameterized
registrations such as `it.each` are skipped. The rule has no rule-local options.

## Effort

The rule runs at `max` and uses the prepared JavaScript and TypeScript facts.

## Fix

Merge repeated cases or make each test assert a different behavior.

## Suppression

A `no-mistakes-disable-line test-no-duplicate-bodies` or
`no-mistakes-disable-next-line test-no-duplicate-bodies` comment with a reason
excludes that registration. Use `no-mistakes-disable-file test-no-duplicate-bodies`
when the whole file needs an exception. A suppression report lists the excluded test and one matching registration.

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
