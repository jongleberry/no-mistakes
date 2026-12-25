---
section: checks
---

### `test-no-retries` reports config parts that it cannot read

[`test-no-retries`](../rules/test-no-retries.md) no longer passes over a part of a
Vitest or Playwright config that it cannot read, such as
`export default makeConfig()`, `mergeConfig(shared, ...)`,
`{ test: testOptions }` or a file without a default export. It reports the part
as `unanalyzable`, so `check` can exit 1 for a config that was clean. Set the
count after that part, list the base config in `tests.vitest.configs` or
`tests.playwright.configs`, or set `unanalyzable: advise`.

The rule, and [`playwright-no-serial`](../rules/playwright-no-serial.md) for
Playwright, now also read a conditional `test` block, a conditional or spread
`projects` list, spread objects, and a conditional that an `options.files`
factory returns. See the
[saved example](../../test-cases/rules/test-no-retries/fixture/unread).
