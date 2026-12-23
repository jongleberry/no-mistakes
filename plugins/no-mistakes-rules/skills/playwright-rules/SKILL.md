---
name: playwright-rules
description: "Load before writing, reviewing, or de-flaking a Playwright or other browser end-to-end test or its seed data, including a pull request that fixes a flaky end-to-end test even when its cause looks clear, or adding data-testid attributes to UI. Lists the defects to avoid and the patterns that need a stated reason: waits, locators, test ids, setup and seeding, network mocking, timeouts."
---

# Playwright rules

MUST NOT is a defect. SHOULD NOT needs a stated reason.

- MUST NOT use `waitForTimeout` or other sleeps; wait for a URL, response, DOM state, or visible signal. Assert short-lived elements such as toasts with auto-waiting `expect(locator)` assertions, not a one-time `isVisible()`, `count()`, or `textContent()` read.
- MUST NOT start a response or event wait after the action that triggers it; create the wait first.
- MUST NOT click a server-rendered control that needs client JavaScript before the page has hydrated; the click lands before the handler is attached, sends no request, and changes nothing. Wait for the app's hydration signal once after each navigation, not before each control; for a control that hydrates on its own later (for example, when it scrolls into view), scroll to it and wait for its own signal. A framework that replays clicks made before hydration is exempt.
- SHOULD NOT import a module that binds a socket when imported (for example, one that starts an API test server) into test files or the Playwright config; each worker process that imports it binds again, colliding on the port or holding the worker open.
- MUST NOT depend on test order or state left by another test; create fresh entities for anything a test mutates.
- SHOULD NOT run browser tests against a dev server; test a production build.
- MUST NOT assume `scrollIntoViewIfNeeded` triggers scroll-driven behavior; scroll for real.
- MUST NOT swallow failures from a locator that the test requires for an action or assertion.
- SHOULD NOT call `browser.newPage()` outside a fixture definition when a shared page fixture is available; receive the shared page fixture instead.
- MUST NOT hide flakiness with large assertion or test timeouts; fix the readiness condition.
- MUST NOT compute unique tokens at module or `describe` scope for use in hooks; generate them inside the hook.
- MUST NOT drive infinite scroll with one raw scroll call; scroll until the awaited request fires.
- SHOULD NOT assert "no horizontal overflow" against short seeded content only; seed at least one item with a long unbroken string, a long URL, or a wide table.
- MUST NOT duplicate HTML ids within the same document tree.
- SHOULD NOT reuse test ids without scoping locators that need to target a single element.
- SHOULD NOT open a later page by URL (`page.goto`, a navigation helper, or a query string such as `?status=dismissed`) when a link, button, or control in the interface leads there; the test passes even when no control reaches that page. Open the starting page by URL once, click through, then assert the landed URL with `expect(page).toHaveURL(...)`, so the goto becomes a URL assertion. State the reason in a comment beside a goto that stays: the URL itself is under test (an emailed or shared link), or the test checks how one page behaves rather than how a user reaches it (a route sweep, or a page loaded right after seeding its state).
- SHOULD NOT run axe after changing the theme or width of a loaded page while CSS transitions can run; it reports colors and positions caught halfway. Turn transitions off (`page.addStyleTag`) first, or set the theme and width before loading.
- SHOULD NOT assume `colorScheme` or `emulateMedia` switches the theme of an app that stores its own; both runs can check the same theme. Set the stored theme and assert which one is active.
- SHOULD NOT log in or build state through the UI; use fixtures or APIs.
- SHOULD NOT mock the network except for third parties, fault injection, or states you cannot seed; seed data instead.
- MUST NOT seed rows in `beforeAll` or `beforeEach` for a shared page that another spec reads from a shared cache or shared state without invalidating that cache (e.g., move shared fixtures to a global seed before cache clearing, isolate app state, or invalidate deterministically).
  - Exceptions: the test reads through a URL unique to the run whose read also avoids a shared cached result; the test reads while signed in and signed-in reads skip the shared cache; reads are uncached or deterministically invalidated after seeding; or the test's assertion does not depend on the seeded rows.
  - A query string added only to bust the cache is not a fix.
  - Flag: a hook that inserts rows into shared state and then opens a fixed cached path that other specs open, or a fixed shared slug seeded from more than one spec file.
