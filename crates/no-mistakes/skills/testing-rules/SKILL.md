---
name: testing-rules
description: "Load before writing, reviewing, or fixing any automated test, test helper, or test runner config such as a coverage threshold, including a pull request that fixes a flaky or failing test even when its cause looks clear (Vitest, Jest, node:test, backend integration tests, React Testing Library, XCTest, xUnit). Lists the test defects to avoid and the patterns that need a stated reason: assertions, mocks, fixtures, isolation, timers, snapshots, coverage. Browser tests also load playwright-rules."
---

# Testing rules

MUST NOT is a defect. SHOULD NOT needs a stated reason.

## Assertions

- MUST NOT write an assertion that cannot fail (literal, self-comparison, mock echo, only checking a value is defined); assert an outcome a defect would change.
- MUST NOT run production code in a test without asserting its outcome.
- MUST NOT name a test for behavior it never asserts.
- SHOULD NOT match error message text; assert type, code, or structured fields.
- MUST NOT inflate coverage with assertions that cannot detect faults in the exercised behavior, or exclude application logic just to pass a threshold.
- MUST NOT treat a passing rerun as a fix for a flaky test. Find the cause when reruns pass, including reruns from Vitest `retry`, Playwright `retries`, Jest `retryTimes`, or CI retry actions. [test-no-retries](https://github.com/jongleberry/no-mistakes/blob/main/docs/rules/test-no-retries.md)
- MUST NOT lower a coverage threshold or loosen a snapshot tolerance, visual baseline, or performance gate to make a flaky or failing test pass. Fix the cause.
- MUST NOT assert something about every item in a collection without asserting it is non-empty; a per-item assertion passes over zero items. Asserting the collection equals `[]` is fine.
- MUST NOT accept "either outcome is fine" when one outcome is a degraded fallback.
- MUST NOT write a regression test whose fixture never reaches the bug's precondition; confirm it fails without the fix.
- SHOULD NOT add a test that locks in a branch you believe is unreachable; delete the branch or prove it reachable.
- SHOULD NOT trust a green exit code; check the number of tests that ran.
- SHOULD NOT recompute the production algorithm in the test; a shared bug cancels out.
- SHOULD NOT assert what a dependency owns (its messages, markup, call order, exact versions or pins); assert your own outcome.
- SHOULD NOT keep a test that only exercises a dependency (including your own packages) and asserts nothing about your code; test the behavior built on it. A contract test for a boundary you own, or a pin you must keep, is fine.
- SHOULD NOT freeze documentation prose in tests unless a consumer parses that exact text; when one does, keep the exact-text assertion and do not loosen it.

## Mocks and boundaries

- MUST NOT mock the module under test; mock transports, clocks, providers, and environment at the boundary.
- MUST NOT replace a mocked module's whole export object; spread the real module and override what you need.
- MUST NOT leave spies, env, timers, or globals unrestored after a test.
- MUST NOT use call-order fakes for calls whose order you do not own; route fakes by method and path.
- MUST NOT add test-only branches or placeholders to production code.
- MUST NOT patch a name the code under test never looks up (the definition instead of the import site); prove the patch is live by asserting a call on a path that should make one, even when the test's contract is no calls.
- MUST NOT patch a process-wide global and assert an exact call count; other code in the process calls it too.
- MUST NOT test that an import has no side effect from a process that already imported it.
- SHOULD NOT mock in integration tests, or rely on mock-only tests where wiring, serialization, transactions, or retries are the contract.

## Isolation and timing

- MUST NOT commit `.only` when it prevents other tests from running.
- SHOULD NOT leave `.skip`, `.todo`, or conditional skips without a stated reason. Tests may be gated on supported platforms.
- MUST NOT share mutable module-scope state between tests, or depend on test order; build state per test.
- MUST NOT mark suites sequential to hide shared state; remove the shared state.
- MUST NOT sleep or use timing waits; await the specific condition with a named deadline.
- SHOULD NOT depend on the real clock; control time in the test.
- SHOULD NOT make a required test depend on a live third party when a fake or recorded response can verify the contract.
- MUST NOT skip a test when a credential or service is missing in CI; fail it.
- MUST NOT assert "nothing happened" before the event that would have caused it has settled.
- MUST NOT leak workers, subscriptions, handles, or console output past the test.
- MUST NOT attach a rejection, event, or response observer after the action that triggers it; register first.
- MUST NOT raise or remove a timeout to hide slowness; fix the wait condition.
- SHOULD NOT let a healthy run use so much of a test's or CI step's timeout that normal variance crosses the limit; cut or split the work instead of raising the limit.
- MUST NOT use fixed identities in a shared store, or reset shared state broadly; randomize ids and clean only what the test owns.
- MUST NOT insert a row with an extreme ordering key (the maximum UUID or timestamp, a date centuries ahead or at the epoch, an all-zero hash) into a table that other tests read in order unless those reads exclude the row and the inserting test deletes it afterward, even on failure. A key range or a per-test tenant filter can isolate those reads. An unscoped ordered read can return the row ahead of the expected fixtures.
- MUST NOT use a reserved time or ID window if writes during setup, the operation under test, or cleanup (including triggered writes) can conflict with other tests or shared data, if rows outside any affected test's fixture scope can affect the read results its assertions rely on (for example through pagination, a limit, or aggregation), or if cleanup can match rows outside the test's own fixtures. A complete bulk read is allowed when the test isolates the rows its assertions rely on and unrelated rows cannot affect the result. An expected constraint rejection against immutable seed data is allowed when the attempt leaves shared data unchanged and cannot interfere with other tests. The scope restriction also applies to unscoped queries from tests that do not reserve a window. Per-test tenant filters can isolate reads and cleanup even when windows overlap. A test may seed its own fixtures inside its window.
- SHOULD NOT scan the live repository checkout from a unit test when a saved fixture can cover the behavior.
- MUST NOT change shared database schema or server settings inside tests; migrate before the suite.
- MUST NOT hardcode dates a test depends on being in the future or past; derive them from the injected clock.

### Exact assertions on shared data

- MUST NOT assert an exact count, list, or whole response from a read that can reach other tests' rows without seeding competing rows yourself. Choose rows that would change the result if isolation broke, such as more higher-ranked rows than the limit, a deleted row, or a row beyond the window. Assert only on your own expected rows. Scope before pagination, ranking, or aggregation. Filtering afterward cannot recover displaced rows. Clean up all fixtures, including competitors, even on failure.

```ts
// Fails isolation review even if the database happens to be empty.
const item = await seedItem();
expect(await topIds({ limit: 2 })).toEqual([item.id]);
```

```ts
// The fixture owns both groups and removes them on teardown.
const item = await fixture.item({ group: mine, score: 1 });
await fixture.items({ group: other, score: 2, count: 3 });
expect(await topIds({ group: mine, limit: 2 })).toEqual([item.id]);
```

- MUST NOT assert an exact query or statement count without naming and establishing every cache state the operation reads. Evict the relevant keys for a cold read or fill and verify them for a warm read. Clear or control fill suppression and expiry explicitly. Neither elapsed time nor a previous request proves a hit. Measure only the operation under test.

```ts
// Fails review because a recent write can prevent this fill.
await readItem(id);
expect(await countQueries(() => readItem(id))).toBe(0);
```

```ts
// Warm read. The fixture restores the clock on teardown.
await fixture.freezeClock();
await fixture.clearFillBlock(id);
await readItem(id);
expect(await fixture.peekCachedItem(id)).toEqual(item);
expect(await countQueries(() => readItem(id))).toBe(0);
```

To centralize cache and clock setup, configure `forbidden-calls` with a glob for test files, file traversal, and targets for the direct APIs. Keep the named helper outside that glob.

## Fixtures and snapshots

- SHOULD NOT fix a bug without a regression test.
- MUST NOT accept a changed snapshot without reviewing the diff, or regenerate snapshots by default in CI.
- MUST NOT put credentials for non-test environments in fixtures.
- SHOULD NOT use real Git SHAs or email domains when synthetic Git SHAs or reserved domains can exercise the same behavior.

## Platform notes

- MUST NOT mock navigation, headers, cookies, or server-only APIs inside the component under test; mock at the framework edge or move the test to the browser.
- MUST NOT let Swift test doubles deliver after `stopLoading()` or share state without synchronization.
- SHOULD NOT share process or filesystem state across .NET tests, or assert private implementation instead of the serialized contract.
- SHOULD NOT use a story as end-to-end setup; keep story data local and deterministic.
