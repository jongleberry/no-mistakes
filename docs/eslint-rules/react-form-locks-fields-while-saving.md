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

## Related rules

- [`react-result-message-needs-live-region`](react-result-message-needs-live-region.md)
