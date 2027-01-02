# `no-mistakes/react-form-locks-fields-while-saving`

## Why

A submit button can stop a second save while the fields still accept edits.
Those edits miss the request and can disappear when the form closes.
This opt-in rule flags editable fields in a form with an `onSubmit` handler
and a button that signals a running request.

## Disallowed

```tsx
<form onSubmit={save}>
  <input value={name} onChange={rename} />
  <button disabled={isSaving}>Save</button>
</form>
```

## Allowed

```tsx
<form onSubmit={save}>
  <fieldset disabled={isSaving}>
    <input value={name} onChange={rename} />
  </fieldset>
  <button disabled={isSaving}>Save</button>
</form>
```

## Limits

A validation check such as `disabled={!isValid}` alone gives no evidence
of a request. A field or fieldset spread can supply a lock. The rule skips
hidden inputs, unknown input types supplied by expressions and unconfigured
components. Literal `disabled={false}` and `readOnly={false}` leave fields
editable. Other expressions can supply a lock at runtime.

## Options

Enable `no-mistakes/react-form-locks-fields-while-saving` explicitly in ESLint or Oxlint.
`fieldComponents` and `buttonComponents` add exact JSX names to native
controls. Both lists start empty. A configured button with `loading` always
counts. For `disabled`, a name must contain a request word, as in
`mutation.isPending`. Set `busyWords` to replace the defaults shown below.

```json
{
  "fieldComponents": ["Input", "Switch"],
  "buttonComponents": ["Button"],
  "busyWords": ["busy", "saving", "pending", "submitting", "loading"]
}
```

## Fix

Disable each field or an enclosing fieldset for the duration of the save.
The fieldset may surround the form. Use `readOnly` only for text fields.
Browsers ignore it on selects, checkboxes, radio buttons and file inputs.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/react-form-locks-fields-while-saving -- The composer preserves edits made after send.
<form onSubmit={send}><textarea /><button disabled={busy}>Send</button></form>
```

You can also name `react-form-locks-fields-while-saving` in a
`no-mistakes-disable-line`, `no-mistakes-disable-next-line` or
`no-mistakes-disable-file` comment. Explain the exception after `--`.

## Related rules

- [`react-result-message-needs-live-region`](react-result-message-needs-live-region.md)
