# `playwright-test-flow`

## Why and when

Check cross-file Playwright test flows. A navigation needs an awaited web-first
assertion or an awaited `page.waitForURL()` on the same page before the next
navigation on that page or the end of the test. A test that navigates also
needs an awaited user action, such as a click, a fill or a hover. Mark navigation-only
tests with the `@smoke` tag on the test or an enclosing Playwright describe
suite.

## Declared navigation helpers

The rule follows readable helper implementations first, even when listed in
`tests.playwright.navigationHelpers`. For example, if `visit(page, path)`
awaits `page.goto(path)` and then `page.waitForURL(path)`, a caller that
awaits `visit(page, "/lake")` and clicks a link passes. A helper that only
navigates still needs a destination assertion and an interaction in the test.

Native `page.goto()` and `page.reload()` calls and page-object methods keep
their ordinary behavior. A readable helper can take extra fixtures or locators.
If analysis stops partway through, the check keeps earlier navigations,
unchecked destinations and disallowed targets. It adds sequential blocks
and takes the largest count across alternatives. If the completed part
already exceeds the limit, the check reports it. If the remaining code
could change the answer, the count stays incomplete.

When the implementation cannot be followed, a declaration such as
`navigationHelpers: ['visit[1]']` establishes one programmatic navigation
per awaited call, including retries. Navigation limits and disallowed target
patterns still apply. An unreadable target stays incomplete when a pattern
needs it.

An unavailable package, an unsupported statement or an unknown call that
receives the page can hide assertions and actions. The caller can settle
both by awaiting a same-page destination assertion and performing a user
action. Otherwise the check names the helper and reports the uncertain
effect as incomplete. Calling `click()` on an unknown return value cannot
prove a user action. Smoke tests still need destination confirmation.

A local function or parameter shadowing an imported name keeps its ordinary
meaning. Only the fallback needs exactly one tracked page.
An ambiguous page, a page captured in options or callbacks, or a helper
call without an await leaves analysis incomplete. Without a declaration
the rule follows helper implementations as before.

## Configuration options and defaults

Write `projects` as an inline array of objects in the Playwright config.
A variable-backed list produces an `incomplete` entry for `projects`.

Enable the rule for a [configured Playwright project](../docs/configuration/tests.md#playwright-file-matchers):

```yaml
rules:
  - rule: playwright-test-flow
    tests:
      playwright: [browser]
    options:
      registrationPackages: ["./fixture", "@suite/fixture"]
      maxNavigationsPerTest: 1
      disallowedNavigationTargetPatterns:
        - "\\.json$"
        - "[?&]q="
```

List exact import specifiers whose named `test` and `expect` exports you trust. Renaming
that import or deriving a local registrar with `test.extend({})` keeps the
proof. The default empty list leaves normal cross-file resolution in place.
Other exports and differently spelled paths still require independent proof.

`maxNavigationsPerTest` is off by default. When set, it limits programmatic
navigations (`page.goto()` and `page.reload()`, including inside followed
page-object methods and popups) on every path through a test: two `if`/`else`
branches or non-falling-through `switch` cases that each navigate once count as
one, fallthrough cases add their navigations, `try`/`catch`/`finally` count the
maximum navigation path across normal, caught, and finalized execution, early
`return` paths do not add later navigations, and a loop whose continuing path
navigates is unbounded and exceeds every limit (a loop path that navigates and
exits with `return` or `throw` runs once and is not repeated).
Link clicks count as user actions, not programmatic navigations, and
`beforeEach` hooks are not analyzed today and do not count.

`disallowedNavigationTargetPatterns` defaults to `[]`. Each entry is a
non-empty Rust regular expression tested against `page.goto()` literal or
template text (including same-file top-level and test-local static strings
bound to `const` or a never-written `let`, and template substitutions). When
non-empty, an unreadable `page.goto()` target (such as a written `let`
binding, a non-static `const`, an imported constant, or a function call) is
reported as `incomplete`, still counts as one navigation, and does not stop
checking the rest of the test.
`page.reload()` has no target URL and does not trigger target-pattern checks.

## What it requires

The check follows named imports and re-exports of a shared registrar derived
from `@playwright/test`, such as a fixture module exporting `base.extend({})`.
It also follows a fixture module that combines those tests with `mergeTests`
imported from `@playwright/test`, including under a local alias.
Registrations that resolve to the same module and export share a proof within
the check's resolver projection. Flow analysis follows the exports used by
registrars, assertions, and page objects. A setup-only import adds no flow work.
For imported page-object classes, it follows explicitly supplied constructor
arguments, statically initialized locator fields, and awaited zero-argument methods whose
bodies use or return those fields. The check follows returned navigation
promises and locators, and treats awaited reloads as navigation. A popup
obtained through `await page.waitForEvent("popup")` has its own page identity.
Assertions on another page and generic boolean assertions leave the
navigation unchecked.

A `let` binding that is never written after its declaration is treated like a
`const`. Assignment, compound and destructuring assignment, `++` or `--`, a
loop-head write, and a write inside a nested function all count as writes.
`using` and `await using` stay `incomplete` because disposal can run any code.

A locator field initialized in a page-object constructor can use either
`{ name: "Panel" }` or `` { name: `Panel` } ``. Both let the check follow the
page object and report missing assertions and actions. A substitution such
as `` { name: `Panel ${page.url()}` } `` makes the flow `incomplete` because
evaluating the option can run code.

Common test-callback forms are lowered directly: `Promise.all([...])`,
inline callbacks that do not capture a tracked or custom test fixture (and do
not navigate on their own parameter, pass it to an async helper, derive a new
page from it, or listen for page `popup` / context `page` events, such as
`page.route` handlers), simple `const` array and object destructuring
(without nested or rest patterns, while preserving bounded nested plain object
and array values), `for…of` loops over non-empty literal arrays, and
`try`/`finally` without `catch`. Pure expressions are also evaluated: `!` and
`typeof`, strict equality (`===`, `!==`), binary operations whose operands are
provably primitive, side-effect-free conditional (`? :`) and logical (`&&`,
`||`, `??`) expressions, computed reads on unescaped plain maps
(including non-exported, read-only top-level `const` flat maps of primitives) with provably
primitive keys, and optional property reads (`?.prop`, `?.[key]`) on plain values. Missing
non-prototype properties on unescaped plain records evaluate as absent (so `??` takes its fallback,
which can change which findings appear when a target becomes known), and `?.[key]` reads that
previously stopped as `incomplete` can now evaluate and report findings. Non-optional member reads
on an absent value that are certain to run — including standalone reads such as `options.label` with
`options` omitted, reads before `?.`, reads after a parenthesized chain such as `(a?.b).c`, and
reads after an optional hop on a defined object — report `incomplete`. Reads that only may run
(inside `if`/`switch` branches, loop bodies, `try`/`catch`, ternary arms, the right side of
`&&`/`||`/`??`, or after a conditional early `return`/`throw`) keep the earlier unknown result.
Unprovable keys, conversion hooks, escaped containers, optional calls outside
`reply?.status()`, and fixture-bearing branches stay `incomplete`. Tests with `if`, `switch`,
`try`/`catch`, and other loops are also lowered and evaluated: proved findings
before an uncertain control-flow block (and non-navigating branches/loops or
`try`/`finally` without `catch`) report, while navigations pending before an
uncertain branch, loop, or `try`/`catch` that may confirm or navigate stay
`incomplete`. `for…of` loops over non-literal iterables bind every name in the
loop head as an untracked value (including defaults, nested patterns, rest,
reassigned variables, and bare assignment targets) so awaited calls or
assertions on them stay `incomplete` rather than emitting false findings. A
conditional early `return` inside an `if`, `switch`, loop, or `try`/`catch`
after a navigation leaves later assertions and user actions conditional, so the
test reports `incomplete`; a conditional `throw` aborts the test instead, so a
guard that throws before an assertion or action stays clean. To avoid
`incomplete`, guard with `test.skip(...)` before navigating or `throw` when a
precondition fails. Calls and assertions on custom test fixtures or
hook-constructed untracked page objects stay `incomplete` when they may perform
a user action or confirm a navigation. When a test callback contains a
statement or expression that cannot be lowered, the `incomplete` entry names it
and its line.

Logging ordinary values such as `console.log({ hasRows: rows.length > 0 })`
or `console.log([user?.name])` stays clean. The rule checks nested expressions,
including computed keys and spreads, for page operations and calls that could
run a navigating callback. An operation it cannot follow makes the test
`incomplete`.

In synchronous and asynchronous callbacks, storing a parameter in a local
array (`push` or `unshift`), Set (`add`) or Map (`set`) is safe on its own.
This assumes the collection is used directly for recognized writes or
logging. Installing an accessor can change what a later write does.
If a method is replaced or the collection escapes through an alias, a call
such as `tabs.push(p)` could navigate and the flow is `incomplete`.
The rule tracks the whole collection after a write. For example,
`tabs.push(p)` followed by `tabs[0].goto('/garden')` makes the test
`incomplete`. The rule cannot distinguish individual slots or keys.

An unused result can still hide an action. For example, if `act` clicks a
button, `const result = { started: act(sessionPage) }` runs it immediately
and makes the flow `incomplete`. The same applies inside array elements,
computed keys, spreads, template substitutions, call arguments and class
static initializers. The rule checks both possible branches when the value
of a condition is unknown.

Storing `{ start: () => act(sessionPage) }` does not run the function.
Function bodies and parameter defaults wait for invocation. Class instance
fields wait for construction, even though their computed keys run when the
class is defined.

A mapper can replace a page with an object whose methods have different
effects. The rule reports `incomplete` when a callback constructs an object
from a tracked value inside `map`, `flatMap`, `reduce` or `reduceRight`.
For example, `[p].map(item => new Panel(item))[0].accept()` could click a
button. An identity mapper alone does not introduce that uncertainty.

Conditions can also run actions before a branch starts. If `act` clicks a
button, `if (Boolean(act(sessionPage)))` reports `incomplete` even without
`await`. Checking `Boolean(act)` only reads the function and stays clean.
The same distinction applies to loop headers and switch expressions.

Passing a callback to an unknown helper can run it. For example,
`{ started: invoke(act) }` reports `incomplete` if `act` may click a button.
A template tag receives its substitutions as arguments and can invoke them
too. Plain string interpolation, storing `{ act }` and logging the function
stay clean.

A local alias of a known plain value remains safe. For example,
`const text = label` still permits `text.trim()` when `label` is a string.
Creating a nested function and leaving it unused does not run its body.
`const ignored = pages.map(visit)` runs `visit` immediately.
A possible page action there makes the flow `incomplete` even if the test
never reads `ignored`.

`Promise.all([act])` preserves the function. The check follows it through
destructuring and checks a later call. In `Promise.all([act(sessionPage)])`
the call has already run, even if the result is ignored.

A getter runs on access, including through a local alias, destructuring
or a spread. For example, `console.log({ ...source })` reads enumerable
getters, while `console.log(source)` leaves them alone.
A getter that calls `act(sessionPage)` makes the flow
`incomplete` when read. Returning the function itself stays clean.

An operation named `find` or `trim` on a page object can navigate, even
when the test awaits its result later. The rule checks the receiver before
treating such a method as synchronous. For example, `(s: string) => s.trim()`
is an ordinary formatter. An array can contain page objects, so the rule
also checks the element type before trusting `items[0].find()`.

Serialization and conversion can call user code. For example,
`JSON.stringify(report)` may call `report.toJSON()` and `String(report)`
may call `report.toString()`. When a callback passes a tracked parameter
to such a conversion without evidence of plain data, the flow is
`incomplete`. Freezing an object preserves its methods, so the same rule
applies to `JSON.stringify(Object.freeze(report))`. Serializing a
frozen record of strings stays clean. The same check
applies to conversions made by `items.map(String)`, `items.join()` and
default sorting. A method named `bind` can also invoke its arguments.
The rule treats binding as deferred only on a known function.

The same distinction applies inside larger expressions. A call to
`JSON.stringify({ toJSON: () => act(page) })` can run the helper even
when the result is just one field of a record. A caught exception can
also hide a call because JavaScript evaluates the thrown value first.
Logging `{ open: () => page.reload() }` alone never runs the function.

Operators and property keys can also run conversion hooks. For example,
`+report` may call `report.valueOf()`, while `!report` does not.
A callback that writes an unknown value through a property or alias
can replace plain data with a page object. Subsequent method calls
then need fresh evidence that their receivers are plain values.
Likewise, the initial accumulator of `reduce` or `reduceRight` can
carry a page object even when the array contains only strings.
A route handler can read `route.request().method()` before continuing
the route because the request came from that route.

Writing a property can run a setter, and updating it can also run a
conversion hook on its previous value. `Object.fromEntries` consumes
an iterator and converts each entry key to a property name.
Likewise, `Promise.all(values)` runs a custom iterator even though it
does not invoke functions stored in an ordinary array. Predicates such
as `Object.is` and `Number.isNaN` do not coerce their arguments.
A container that holds a callback does not establish that every member
has the built-in function method `bind`.

An array spread consumes its iterator even in a log. Deep cloning
can read nested getters. Calling a returned function also runs code,
so an unresolved call target makes the flow incomplete. By contrast,
mapping with a generator function and discarding the iterators does
not run their bodies.

A literal console format string can change what runs. For example,
`console.log('%j', report)` can call `report.toJSON()`, while an
escaped `%%j` does not consume an argument. JSON formatting skips
custom inspection, which can still run for a trailing argument.
Resolving an object with a
`then` method in `Promise.all` can also run code without an explicit call.
Freezing that object preserves its method. Even an unformatted log
can run a custom inspection hook. A successful `console.assert` still
evaluates its arguments but skips message formatting. `Array.from`
uses an iterator when present. Its fallback reads length and in-range
indexes. Numeric conversion of an array first converts its elements to
strings. A write can reach an inherited setter unless an own property
shadows it. The same lookup order applies to conversion methods.
`Object.values` reads only own enumerable string keys. Object spread
and `Object.assign` also read enumerable symbol keys. Extra arguments
to `Number` are evaluated, but only its first argument is converted. Advancing a generator through `yield*` consumes the delegated
iterator. A consumer reads `done` before deciding whether to read
`value`. Storing the generator leaves both bodies deferred.
Returning a callback from a simple synchronous factory leaves it
deferred until a caller invokes it.
A computed key can name `then`, and `String.raw` can read getters on
its nested array of segments. The rule treats numeric array indexes
as plain values even when the elements themselves are page objects.
A sort comparator receives two elements and has no index parameter.
Index formatting also stays clean for literal and unannotated arrays.
Inherited `then` methods, rest-pattern defaults, and conversions of
console timer or counter labels can all run user code.
Primitive conversions can also use inherited hooks. Reading property
names with `Object.getOwnPropertyNames` does not invoke those hooks.
A call to `tools.read()` leaves a sibling `tools.reload` function
deferred when the rule can follow the full path through a literal.
A descriptor lookup converts the key without coercing its target.
Shallow array reads leave element getters alone, and `console.dir`
disables custom inspection by default. Numeric index inference requires
an array because `Set.forEach` repeats the value and `Map.forEach`
passes the key as its second argument.
A `for…of` loop starts iteration even when its body is empty.
`Object.fromEntries` reads both positions of each pair, and JSON
serialization can run getters on the object returned by `toJSON`.
Recursive reads also follow the results of getters. Saving a callback
returned by a getter leaves it deferred until invocation. Primitive
conversions ignore unrelated getters, and awaiting a thenable can
invoke its `then` method even inside an unused object field.
When `toJSON` replaces a value, JSON skips the original properties
and still checks hooks on the replacement’s children. `Object.assign`
reads source getters and writes the target, which can invoke setters.
Only matching source keys trigger setters when the keys are known.
Number conversion tries `valueOf` first, while string conversion tries
`toString` first. A known primitive result skips the fallback hook.
Generator parameter defaults run at creation, while the generator
body waits for iteration.
Consuming a custom iterator can call `next` on a separate object.
A getter that supplies an entry key can trigger conversion of its
return value. A nested property write can reach a setter through
an ordinary field, an array element or a getter.

A method name alone cannot identify a dialog, response, request or route.
For example, `page.on('dialog', dialog => dialog.accept())` stays clean.
Calling the same callback with a page object could click a button, so the
rule reports `incomplete` unless the tracked page supplies the matching
event or route.

### Helper functions

A call that hands a page, context, locator, or page object to a plain
identifier or import is followed. It can be a function declaration, a `const`
or never-written `let` arrow or function expression, or a default export, at
the top level of the same file or imported through re-exports and `tsconfig`
aliases. Helpers can call helpers, 16 deep.

An awaited literal import can supply the helper through a destructured
binding or an omitted override. For example, these calls have the same
effect when `options` was omitted and both exports resolve to the same
function.

```ts
const { open: enter } = await import("./nav");
await enter(page, "/orders");
```

```ts
const enter = options?.open ?? (await import("./nav")).open;
await enter(page, "/orders");
```

The check follows the binding in scope. A parameter or another local with
the same name cannot stand in for that import. A supplied override, computed
specifier, unreadable module or missing export leaves the flow incomplete.
The check also follows a function declaration inside a suite when it can
evaluate the body without capturing suite-local state.

- A readable helper can receive an inline callback when it invokes that
  callback exactly once on every path and awaits or returns its result.
  Forwarding through another helper that meets the same rule is followed
  within the helper depth limit. Write the helper as
  `async function runOnce(fn) { await fn(); }` or return the callback result.
  An external callee, or one that stores the callback, calls it in a loop,
  retries or races it, catches its error, calls it conditionally or more than
  once, or does not await or return its result stays `incomplete`.
- A parameter takes the value the call passes, or its literal or `{}` default.
  A non-literal default is accepted when the caller supplies a provably defined
  argument; omitting it or passing an unknown value stays `incomplete`. An
  object literal of names, literals, and templates passes its properties. An
  identifier rest parameter (`...args`) forwards its remaining arguments as a
  sequence to nested calls. Read a known slot with a numeric literal such as
  `args[0]`. A missing slot, dynamic index, mutation or alias of the rest array
  makes the indexed read `incomplete`.
- `maxNavigationsPerTest` and `disallowedNavigationTargetPatterns` follow
  branches, loops, `switch`, and `try` inside a helper. A target that is still
  unknown behaves like `page.goto(unknown)`.
- The assertion and action checks report `incomplete` when a helper navigates,
  or confirms a destination, inside or after a branch, loop, `switch`, or
  `try`, and a user action there does not count. The exception is a leading
  `if` whose branches fall through with no early exit, in a helper that ends
  with `return <value>` (not a bare `return`): the check follows the helper's
  remaining linear statements through that `return` (an action inside just one
  branch still does not establish an unconditional interaction).
- For a query check, use
  `await expect(page).toHaveURL(url => url.searchParams.get('view') === 'grid')`.
  Keep the key literal and compare directly with a string, `null`, or a
  stable binding. Calls in the comparison can have unknown effects.
- A single `reply?.status()` read on the direct result of an awaited page
  `goto` or `reload` does not confirm the destination. Add a same-page
  web-first assertion or await `waitForURL` as well.
- A helper's condition may only call locators and state reads (`isVisible()`,
  `count()`, `url()`) on a page or locator.
- A followed helper makes a `@playwright/test` test checked like a
  shared-fixture one, even if it never navigates, because the single-file lint
  rules skip it.
- After a helper hands its options object to a call that cannot be followed,
  its properties are unknown, not their defaults.

These stay `incomplete`: a namespace or object member (`nav.open(page)`), a
wrapped function (`retry(async (page) => {})`), a nested function that captures
suite-local state or is reassigned, a generator, a destructured rest parameter or an
unresolved spread argument, a reassigned parameter, a
parameter default that is not a literal or `{}` when omitted or unknown, a body with a written `let` or a `using`/`await using` declaration, destructuring with
rest or nesting, or a
function declaration inside a followed helper, a `for` loop over anything holding a fixture, a
method call on an options object that holds a page, a route to a page or locator that
the check does not track (`opener()`, `frames()`, `context.pages()`,
`context.browser()`, `page.$()`, `locator.all()`, a `page.on()` listener,
`dialog.page()`), a `Promise.all([...])` that both navigates and confirms a destination (in
either order), `test.step(...)`, an inline callback capturing a tracked or
custom test fixture when the receiving helper cannot prove exactly-once
awaited or returned invocation, and a navigating helper that is not awaited.
`locator.page()` is the locator's own page, in helpers and test bodies. Write the helper as a top-level function with `const` or never-written `let` bindings,
and `await` it.

Locators combined with `and()` or `or()` must belong to the same page and
frame. Two locators from the same frame binding can confirm a destination.
Combining a page locator with a locator inside an iframe cannot.

The rule reports incomplete analysis for conditional callbacks on shared
registrars and for imported registrar factories, including inline awaited
calls. If the event name in `page.waitForEvent()` is unresolved, the rule
reports calls on the result or its properties, such as `popup.keyboard.press()`,
because the result could be a popup.
Waiting for a known non-popup event does not create a page.

The `incomplete` report gives the test's file, line, and reason when the
registrar for a callback with a `page` or `context` fixture cannot be resolved,
or when the evaluator cannot follow a statement in a Playwright test. This includes ambiguous re-exports, unsupported fixture wrappers or page-object
constructors, and calls that pass a page to a function the check cannot
follow. Analysis is also incomplete if a test needs more than 256 helper,
page-object method, or field evaluations.

If a selected spec fails to parse, `file` is relative to the check root for
specs under that root. For specs in an external `testDir`, `file` is the
normalized absolute path. In both cases, `message` includes the parser details.

A click, hover or other action with a `trial: true` option is no interaction, and
one with a runtime-dependent `trial` option cannot establish interaction on its own.
Neither do `focus()` and `mouse.move()`. A later action with known non-trial options satisfies the
interaction requirement only if the test awaits it.

## Counterexample

```ts
// fixtures.ts
import { test as base } from "@playwright/test";
export const test = base.extend({});
```

```ts
// orders.spec.ts
import { test } from "./fixtures";

test("opens orders", async ({ page }) => {
  await page.goto("/orders"); // Missing destination assertion and interaction
});
```

## Valid example

The callback asserts on the destination and performs a user action.

```ts
import { expect } from "@playwright/test";
import { test } from "./fixtures";

test("filters orders", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading", { name: "Orders" })).toBeVisible();
  await page.getByRole("button", { name: "Filter" }).click();
});
```

## Fix

Add the missing web-first assertion or user action. Use direct, ordered
statements with static property names and stable bindings. For a conditional
early `return` after a navigation, guard with `test.skip(...)` before
navigating or `throw` when a precondition fails.

## Options

The rule is disabled by default.

- `registrationPackages`: array of exact module specifiers, defaulting to `[]`.
  A listed module supplies the named `test` and `expect` exports, including
  renamed imports. This adds to normal cross-file resolution and applies only
  to selected test files.
- `maxNavigationsPerTest`: optional nonnegative integer, unset by default. Caps
  programmatic navigations (`page.goto()` and `page.reload()`) along any path
  through a test.
- `disallowedNavigationTargetPatterns`: array of non-empty regular expression
  strings, defaulting to `[]`. Rejects matching `page.goto()` targets and
  reports unreadable targets as `incomplete`.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

Use the
navigation assertion lint
and interaction lint for
plain tests. Their `registrationPackages` list replaces the default test source.
Include `@playwright/test` alongside fixture modules for mixed registrations.
Direct named Playwright assertions remain available.

## Suppression

Add `// no-mistakes-disable-next-line playwright-test-flow -- <reason>` above
the reported test registration or navigation. For a navigation in a page
object, place the comment above the call in the test. The rule also supports
`no-mistakes-disable-line` and `no-mistakes-disable-file`.
