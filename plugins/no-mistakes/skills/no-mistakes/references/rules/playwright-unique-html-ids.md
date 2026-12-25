# `playwright-unique-html-ids`

Requires unique HTML `id` values in Playwright selector analysis.

```yaml
rules:
  - rule: playwright-unique-html-ids
    scope: repository
```

Counterexample: two rendered elements use `id="submit"`.

Fix: make IDs unique, suppress the intentional finding, or disable the rule for
the relevant target.

Use `no-mistakes-disable-file`, `no-mistakes-disable-line`, or
`no-mistakes-disable-next-line` for intentional exceptions; `htmlIds: false` is
not a suppression directive.

This rule scans HTML IDs independently of
[`tests.playwright.selectors.htmlIds`](../docs/configuration/tests.md). Setting
`htmlIds: false` keeps IDs out of `playwright-coverage`, but does not suppress
duplicate-ID findings from `playwright-unique-html-ids`.

When `tests.playwright: [<project>]` targets a Playwright project and more
than one `type: nextjs` project is configured, that Playwright project needs
a frontend-app binding — see
[Multiple frontend apps](../docs/configuration/tests.md#multiple-frontend-apps).

## Why and when

Use this rule when HTML IDs are used as DOM hooks, fragment targets, labels, or
accessibility relationships and must remain unique within the analyzed app.

## What it catches/requires

Every selected literal HTML `id` value must have one owner in the rule's
analyzed surface. The rule is independent of Playwright test-ID coverage.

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

There are no rule-local options. The rule uses the selected project or
repository scope and scans the configured source universe; Playwright
`selectors.htmlIds` only affects coverage, not this rule.

## Analysis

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

- Supports `low` and `max` (default `max`). **Max**: resolves identifier, helper, conditional, and imported `id` bindings. **Low**: accepts only string-literal IDs and props with literal defaults and routes other expressions to `unanalyzable`. No partner rule is required; if any application is not `low`, the invocation stays at `max`.

`effort: max` is the default. It resolves supported identifier, helper,
conditional, and imported bindings before judging HTML ID uniqueness.

At effective `effort: low`, uniqueness accepts a string literal HTML ID,
including a JSX expression such as `id={"profile-title"}`, or a prop with a
literal default:

```tsx
<h1 id="profile-title">Profile</h1>
<section id={"account-settings"} />
```

An ID expression that does not establish a literal value, such as an identifier
or helper result, is unanalyzable at low. It does not count as uniqueness
evidence. The diagnostic names the static rewrite: use a literal `id` value.
The shared `unanalyzable` policy controls the result: `report` fails, `advise`
emits a non-failing advisory, and `ignore` skips it.

`selectors.htmlIds: false` only excludes HTML IDs from coverage analysis; it
does not disable this uniqueness rule. These syntax checks require no companion
rule. If any enabled application of this rule is not `low`, the invocation
keeps `max` analysis for the rule. If another Playwright selector consumer is
configured at `max`, its demand also keeps shared selector recovery enabled.

### Unanalyzable inputs

At max effort, `options.unanalyzable` decides about
[uncertain values](#uncertain-values) that another element has or may have too,
and an element without any readable value supplies no duplicate evidence:

```text
web/app/row.tsx:8: selector [id="row-empty"] may be duplicated, but this is unanalyzable: a call, a computed key or a later write decides whether the element gets this value; use a literal or a constant
```

At low effort, the option decides about every value that is not a literal.

- Inputs this rule cannot prove (at low effort, an `id` given by an identifier or helper result) follow `options.unanalyzable`:
  - `report` (default): fails as a finding, e.g. `web/app/page.tsx:12: selector [id="{id}"] is unanalyzable at effort low`.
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
      <label htmlFor="email">Email</label>
      <input id="email" />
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
      <section id="results" />
      <aside id="results" />
    </>
  );
}
```

## Fix

Rename one ID and update every `htmlFor`, fragment URL, or selector that refers
to it. Scope the rule to one frontend app when duplicate IDs belong to
independent applications.

## Suppression

Use `no-mistakes-disable-line playwright-unique-html-ids`,
`no-mistakes-disable-next-line`, or the file directive for a documented legacy
exception. `htmlIds: false` is not suppression.

## Limitations

Playwright file discovery skips a directory segment named `.git`,
`node_modules`, `target`, `dist`, `build`, `coverage`, or `test-results`,
even when the file is tracked. Duplicate HTML IDs that live only under
`src/components/build/` are not reported.

```tsx
// src/components/build/Results.tsx
<section id="results" />
<aside id="results" />
```

## Related rules

[`playwright-unique-test-ids`](playwright-unique-test-ids.md) checks configured
test-ID values, while [`playwright-coverage`](playwright-coverage.md) checks
whether routes and selectors have test evidence.
