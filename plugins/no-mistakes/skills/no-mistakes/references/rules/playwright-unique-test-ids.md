# `playwright-unique-test-ids`

Requires unique configured test ID values in Playwright selector analysis.

```yaml
rules:
  - rule: playwright-unique-test-ids
    scope: repository
```

Counterexample: two components in the same analyzed surface use
`data-testid="save"`.

Fix: rename one selector or scope the components so coverage is unambiguous.

Keep imported ID maps immutable. Passing any alias to a helper can make reads
through all names for that map uncertain. Pass the individual string instead.
Copying a plain string map with object spread or writing another known key
leaves the original ID verifiable through a second import.

## Multiple frontend apps

The "same analyzed surface" is per rule application, not repository-wide: two
apps in a monorepo using the same `data-pw` value are **not** flagged when
each `playwright-unique-test-ids` application is bound to its own app (see
[Multiple frontend apps](../docs/configuration/tests.md#multiple-frontend-apps)),
since each scan only ever sees its own app's occurrences.

To check uniqueness across apps, bind one Playwright project to one of the
apps and widen its `selectorRoots` to the shared parent directory. The binding
is required: with more than one `type: nextjs` project, a repository-scoped
rule cannot tell which app the Playwright project exercises.

```yaml
projects:
  web:
    type: nextjs
    root: apps/web
  admin:
    type: nextjs
    root: apps/admin
tests:
  playwright:
    configs: playwright.config.ts
    apps:
      all-apps:
        project: web
        selectorRoots: [apps]
rules:
  - rule: playwright-unique-test-ids
    tests:
      playwright: [all-apps]
```

## Why and when

Use this rule when `data-testid`, `data-pw`, or another configured test hook is
the stable contract between components and Playwright tests.

## What it catches/requires

Each configured test-ID value must identify at most one component in the rule's
analyzed surface. App bindings define the surface; duplicate values in two
independent apps are allowed when each rule application is app-scoped.

## Options and defaults

Components are read from `tests.playwright.selectorRoots`, else from the
`type: nextjs` project, else from `app`. A selector root that holds no source
file gives an advisory on the config file, which never fails the check. Set the
roots to the folders that hold your components:

```yaml
tests:
  playwright:
    selectorRoots: [src]
```

There are no uniqueness-specific options. The configured selector attributes
and roots under `tests.playwright` determine which values are considered.
Shared `effort` and `unanalyzable` options apply as described below.

## Analysis

Playwright `testMatch` and `testIgnore` support static string/RegExp matchers.
Unsupported matcher values produce config-file and property-line warnings while
other checks continue; see [file matchers](../docs/configuration/tests.md#playwright-file-matchers).
Matcher uncertainty does not change which selector shapes this rule judges.

### Which values are read

A selector counts when its value can be read from the source without running it:

- a string or template literal written in the attribute, the string branches of
  a ternary or logical expression, and a prop's literal default
- a name bound to a string. A name declared at the top level of a module, in the
  file or imported, gives an uncertain value when something writes it later
- inside a function or block, a name holds its first value and then what each
  write gives it, in source order. Assigning `null` or `undefined` adds no
  string. A plain assignment or a destructuring always runs when it stands
  directly where the name is declared and nothing reads the name before it. It
  starts again from what it gives, which is no string when that cannot be read,
  and later writes still count. A write inside `if`, `switch`, a loop, `try` or a
  nested function, in the head of a `for…of` or `for…in`, or with `??=`, `||=` or
  `&&=`, only adds to what came before
- a write made from the name keeps the old strings. They stay as they were when
  the name can be its result (`id || next`, `flag ? "new" : id`), and are
  uncertain when the name is only used (`id + "-x"`, `id += "-x"`,
  `format(id)`), also as a destructuring default (`{ id = id }`)
- when a function declaration reads the name, a write outside it keeps the
  earlier strings, as uncertain
- one member of an object literal: `IDS.save`, `IDS["save"]`, `STEPS[1]`, also
  with `?.` or backticks, `IDS[KEY]` when `KEY` is a string or number constant
  of the same file, and `const { save } = IDS`
- every non-computed member for any other computed read, such as `IDS[kind]`. They are
  uncertain when the key is imported, a member of an `enum` or a member of
  another object literal, because such a key names one member only
- a direct call of a function declared in the file, or of an unchanged `const`
  function: the strings it returns. Reaching the end of the body, or returning
  `null` or `undefined`, adds no string. A function with parameters gives
  uncertain values, unless its only return is sure to be a string: a literal, a
  template without a placeholder, a member, a call, or a constant of the same
  file set to such a string. An imported constant stays uncertain, because what
  one call returns says nothing of another
- the same forms imported by name or as a default, including a name exported
  with `export { NAME }`

A function that can give several strings may give a different one each time,
and so may a computed read of an object with several members, even when only one
of them can be read. The unique-selector rules therefore do not count two such
evaluations against each other. One evaluation used twice (`const id =
toneId(on)` on two elements) still counts, and so do calls of the same
function whose arguments are all the same literals.

#### Uncertain values

An element may never get an uncertain value, so no rule reports one as an
ordinary finding. It follows `options.unanalyzable` instead, also at
`effort: max`:

- `playwright-coverage` says that the value has no locator, or names the candidate test files when test selection could not be confirmed
- the unique-selector rules say that it may repeat the value of another element.
  Two elements that share one evaluation are a definite duplicate, unless the
  function can also return something that cannot be read

Test plans and Playwright edges use uncertain values like any other, so a spec
that looks for one of them is selected.

Only relative import paths are followed, not tsconfig aliases, packages, or
`export ... from`. Names are resolved by scope, so a prop or parameter that
shadows a constant is not read as that constant. No named member is read from an
object with a written member, and nothing from a member that a later spread may
replace, from a missing key, from a whole object or function, or from a function
that returns its argument. In brackets (`IDS["save"]`), a hidden member gives every
member, uncertain. A member of a member (`IDS.form.save`), a member with a computed key (`{ [Kind.A]: "a-id" }`; a string-literal computed key such as `["a-b"]` is only read by name, not by `IDS[kind]`), an array (`LIST[0]`),
an `enum`, `Object.freeze({ … })`, `import * as IDS`, and a destructured name
that is nested, has a default or comes from an array are not read. A computed
read still gives the object literal's strings after a member write. The string of a member
that is written by name in a top-level object is uncertain. So are the strings of a reassigned object or
function that is top-level, or that a write may or may not replace.

### Effort

- Supports `low` and `max` (default `max`). **Max**: recovers identifier, helper, ternary, map, and imported bindings into exact test IDs. **Low**: accepts only string-literal attributes and props with literal defaults and routes other shapes to `unanalyzable`. No partner rule is required; if any application is not `low`, the invocation stays at `max`.

`effort: max` is the default. It recovers identifier, helper, ternary, object
map, and imported bindings into exact test IDs before judging uniqueness.

At effective `effort: low`, uniqueness accepts only:

- a string literal attribute, including JSX `data-testid={"save"}`
- a prop whose default is a string literal, matching `playwright-literals`

```tsx
<button data-testid="save-profile" />
<button data-testid={"cancel-profile"} />
function SaveButton({ testId = "save-button" }) {
  return <button data-testid={testId} />;
}
```

Every other shape is unanalyzable: an identifier without a literal default, a
ternary or logical leaf, a template, a helper call, or a cross-file binding.
The diagnostic names the rewrite:

```text
web/app/page.tsx:12: selector [data-testid="{id}"] is unanalyzable at effort low; use a literal test id such as data-testid="save-button", or a prop with a literal default
```

The shared `unanalyzable` policy controls that diagnostic: `report` fails,
`advise` emits a non-failing advisory, and `ignore` skips it. Rejected shapes
are never uniqueness evidence under any of those policies.

HTML IDs requested only with `tests.playwright.selectors.htmlIds: true` for
coverage do not produce this rule's low-effort uncertainty diagnostics. Use
`playwright-unique-html-ids` to check them. If `id` is explicitly configured in
`selectors.testIds` or as a `componentTestIds` mapping value, it remains a test-ID
hook and follows this rule's `unanalyzable` policy. Enabling the HTML-ID rule
routes HTML-ID uncertainty to that rule without duplicate test-ID diagnostics.

The lower-level Rust `playwright::rules::check` adapter returns findings only.
Use aggregate `check` or the async Node check API to receive non-failing
`advise` diagnostics as well.

These syntax proofs do not require a companion rule. The rule checks each
selector once, so if any enabled application of this rule is not `low`, the
invocation stays at `max` and does not rewrite the other application's
findings. Identifier recovery is skipped only when every Playwright selector
consumer in the invocation is effectively `low`; a max `playwright-coverage`
application still recovers values, and this rule then treats recovered exact
IDs as unanalyzable rather than uniqueness hits.

Suppress a low-effort shape on its own line:

```tsx
// no-mistakes-disable-next-line playwright-unique-test-ids
<button data-testid={id} />
```

### Unanalyzable inputs

At max effort, `options.unanalyzable` decides about
[uncertain values](#uncertain-values) that another element has or may have too,
and an element without any readable value supplies no duplicate evidence:

```text
web/app/row.tsx:8: selector [data-testid="row-empty"] may be duplicated, but this is unanalyzable: a call, a computed key or a later write decides whether the element gets this value; use a literal or a constant
```

At low effort, the option decides about every value that is not a literal.

- Inputs this rule cannot prove (at low effort, an identifier without a literal default, a ternary, template, helper call, or cross-file binding) follow `options.unanalyzable`:
  - `report` (default): fails as a finding, e.g. `web/app/page.tsx:12: selector [data-testid="{id}"] is unanalyzable at effort low`.
  - `advise`: a non-failing advisory.
  - `ignore`: omitted.

  Definite violations remain findings under every policy.

## Valid example

```tsx
// next.config.ts
export default {};

// app/page.tsx
export default function Page() {
  return (
    <>
      <button data-pw="save-profile">Save</button>
      <button data-pw="cancel-profile">Cancel</button>
    </>
  );
}
```

## Counterexample

```tsx
// next.config.ts
export default {};

// app/page.tsx
export default function Page() {
  return (
    <>
      <SaveButton data-pw="save" />
      <DeleteButton data-pw="save" />
    </>
  );
}
```

## Fix

Give each independently addressable control a distinct value, or bind the
rule to the correct frontend app/selector roots.

## Suppression

Use `no-mistakes-disable-line playwright-unique-test-ids`,
`no-mistakes-disable-next-line`, or `no-mistakes-disable-file` for an
intentional compatibility alias. Prefer app scoping when the duplicate is
cross-application rather than a true collision.

## Limitations

Playwright file discovery skips a directory segment named `.git`,
`node_modules`, `target`, `dist`, `build`, `coverage`, or `test-results`,
even when the file is tracked. Duplicate test IDs that live only under
`src/components/build/` are not reported.

```tsx
// src/components/build/SaveButton.tsx and src/components/build/DeleteButton.tsx
<button data-pw="save" />
<button data-pw="save" />
```

## Related rules

[`playwright-prefer-test-id-locators`](playwright-prefer-test-id-locators.md)
encourages using these hooks; [`playwright-coverage`](playwright-coverage.md)
checks that tested hooks are actually exercised.
