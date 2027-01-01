# `no-mistakes/react-result-message-needs-live-region`

## Why

After an action, a screen reader can miss a result conveyed only by color.
This opt-in rule flags conditional JSX with a configured result class when
the condition or content names an error, success or message. An `id` alone
does not announce text. These examples use `text-destructive` as a result class.

## Disallowed

```tsx
<div>{error && <p className="text-destructive">{error}</p>}</div>
```

## Allowed

```tsx
<div role="alert">{error && <p className="text-destructive">{error}</p>}</div>
```

## Limits

The rule recognizes `&&`, `||`, `??`, ternaries and conditional returns.
It follows conditions and announcing ancestors through child expressions,
including arrays and inline `map` and `flatMap` callbacks. It skips class
variables and unfamiliar result names such as `problem`. A role, `aria-live`,
an `output`, a configured alert or a spread on the element or an ancestor
can provide an announcement. The rule cannot verify what a screen reader says.

## Options

Enable `no-mistakes/react-result-message-needs-live-region` explicitly in ESLint or Oxlint.
`resultClasses` lists exact tokens in a literal `className`. Without a list
the rule does nothing. `alertComponents` lists exact JSX names that already
announce results. Neither list has default entries.

```json
{
  "resultClasses": ["text-destructive", "text-green-700"],
  "alertComponents": ["Alert"]
}
```

## Fix

Give errors `role="alert"`. For success, keep an empty `<output>` or
`role="status"` container mounted before updating its text.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/react-result-message-needs-live-region -- The error is present in the initial HTML.
const notice = error && <p className="text-destructive">{error}</p>
```

You can also name `react-result-message-needs-live-region` in a
`no-mistakes-disable-line`, `no-mistakes-disable-next-line` or
`no-mistakes-disable-file` comment. Explain the exception after `--`.

## Related rules

- [`react-form-locks-fields-while-saving`](react-form-locks-fields-while-saving.md)
