# `no-mistakes/playwright-assert-after-navigation`

## Why

A successful navigation can land on an error page or leave the destination UI
unready. An awaited Playwright assertion checks the URL or the relevant
destination UI and retries while the page renders.

## Disallowed

```ts
import { expect, test } from "@playwright/test";

test("opens settings and orders", async ({ page }) => {
  await page.goto("/settings");
  expect(await page.getByRole("heading").isVisible()).toBe(true);
  await page.getByRole("link", { name: "Orders" }).click();
  await expect(page).toHaveURL("/orders");
});
```

The visibility read samples the page once. The URL assertion confirms where
the click landed, so an assertion on the destination must still follow it.

## Allowed

```ts
import { expect, test } from "@playwright/test";

test("opens settings and orders", async ({ page }) => {
  await page.goto("/settings");
  await expect(page.getByRole("heading")).toHaveText("Settings");

  await page.getByRole("link", { name: "Orders" }).click();
  await expect(page).toHaveURL("/orders");
  await expect(page.getByRole("heading")).toHaveText("Orders");
});
```

## Fix

Use an awaited web-first matcher on the page or a locator on that page before
navigating again or finishing the test.

An awaited `page.goto()` starts a navigation. An awaited action such as
`click()` or `press()` on a page, its locator, or its input device starts a
navigation when followed by `page.waitForURL()` or a positive `expect(page).toHaveURL()`.
The URL check serves as the boundary for that action. Follow it with a
destination assertion such as a heading, title, screenshot, or page-level
ARIA snapshot (`expect(page).toMatchAriaSnapshot(...)`) check. A URL
assertion can satisfy the rule after a direct `goto()`.

## Options

Enable the rule with `"no-mistakes/playwright-assert-after-navigation": "error"`.
It is opt-in. This rule has no options.

## Analysis scope

The rule follows Playwright test callbacks, awaited `test.step()` callbacks,
and statically resolved same-file function calls. It tracks the built-in page
fixture, pages opened through the built-in browser and context fixtures, and
locators derived from those pages. Static aliases, explicit helper arguments,
inline object arguments with destructured parameters, and resolvable parameter
defaults preserve the page association.

The rule does not inspect imported helper bodies or follow re-exports. An
imported navigation is outside its scope. After a known navigation, an awaited
imported call receiving the page or its locator makes the outstanding assertion
unknown, so the rule stays quiet for that obligation. A web-first-shaped matcher
using an imported, unverified `expect` also leaves its page unknown; it does
not confirm a navigation. An unrelated imported call or an
imported call without `await` does not clear a known obligation. Use a direct
same-file assertion when the test needs a definite result.

The rule analyzes statement order, assignments, and evaluated parts of call
arguments, arrays, objects, templates, and optional receivers. It follows deferred
`waitForURL()` promises bound to `const` identifiers, conditional branches, and
short-circuit expressions. A literal condition selects only its reachable arm.
A stable same-file constant can identify a Playwright method on a tracked page
or locator. A same-file identity function can pass a test callback through. Each path where an action runs needs a destination assertion after
its URL check.
A branch join keeps a bounded number of action combinations distinct and summarizes any
additional paths, retaining their pending checks and possible actions.
Statically known `undefined` arguments use resolvable parameter and destructuring
defaults, including when forwarded through same-file helpers.
Helper inspection stops at a bounded recursion depth and inspection budget while
preserving pending navigation obligations.

In an awaited `Promise.all()` with an inline array, the rule follows each
member and recognizes an action paired with a URL check, including a check
inside a resolved same-file helper. Explicitly awaited members run
sequentially in array order while promise-valued members stay concurrent. A URL
check consumes one matching action. A later action can match a later check. The
destination assertion can follow the URL check within that helper or run after
the group resolves. For consecutive awaited clicks on one page, put each URL
check after its click. A sequential URL check consumes the latest available
action on that page. A promise-valued member that clicks through multiple
destinations can leave an intermediate destination unchecked by the rule.
Use sequential click, URL check, and assertion steps for each destination.
A conditional promise member can lose its branch association between operand
evaluation and completion. Keep the navigation and assertion together in an
explicitly awaited branch. Start a fresh URL wait for each group because
reusing a settled wait can associate it with a later action.

The rule skips hooks and the bodies of loops, switch statements, and
unresolved calls. It skips the entire `try` statement, including its `catch`
and `finally` blocks. A navigation found before such a statement still needs
an assertion in supported flow. For example, put the assertion after a loop
that only collects destination details.

## Suppression

```ts
import { test } from "@playwright/test";

test("captures the settings viewport for manual review", async ({ page }) => {
  // no-mistakes-disable-next-line playwright-assert-after-navigation -- screenshot for manual review
  await page.goto("/settings");
  await page.screenshot({ path: "settings.png" });
});
```

The rule also accepts `no-mistakes-disable-line`,
`no-mistakes-disable-file`, qualified rule names, and standard ESLint
suppression comments.

## Related rules

- [`playwright-assertion-timeout-cap`](playwright-assertion-timeout-cap.md) caps
  the timeout on web-first assertions.
- [`playwright-no-swallowed-visibility`](playwright-no-swallowed-visibility.md)
  detects visibility checks that turn a failure into a boolean.
