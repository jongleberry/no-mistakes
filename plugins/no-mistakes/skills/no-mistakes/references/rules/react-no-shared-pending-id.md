# `react-no-shared-pending-id`

Reports React lists that guard concurrent row actions with a single shared
`useState` value compared against each row's ID while an awaited write
overwrites and unconditionally clears that shared state.

```yaml
version: 2
projects:
  web:
    root: web
rules:
  - rule: react-no-shared-pending-id
    projects: [web]
```

## Why and when

Enable this check in React source that renders lists or tables with per-row
async mutations. When row A and row B share one scalar pending ID and each row
only disables itself when `pendingId === row.id`, clicking row B overwrites
row A's ID (unlocking row A), and row A finishing unconditionally clears row
B's lock, allowing duplicate writes on both rows.

## What it catches

A definite finding requires all of these resolved through bindings (never by
identifier name):

- A row-specific guard (`disabled` or `aria-disabled`) comparing one scalar
  `useState` value against the row's own ID inside a list iteration (or across
  two or more distinct row IDs), with no global lock on the control or handler.
- A handler bound to that row that sets the same state to the row's ID before
  an awaited write (excluding latest-only reads).
- An unconditional clear (`null`, `undefined`, `""`, or `() => null`) of that
  state that runs afterwards (for example in `finally`).

Check destructured parameters, local ID aliases and named map callbacks as
you would an inline `row.id` comparison. A string property access such as
`row["id"]` is equivalent. Review dynamic properties, conversions, template
keys and opaque table cell renderers under `options.unanalyzable`.

When checking a busy flag, follow every operand of `||` through object and
array hook returns and child props. Only a lock covering the same write
serializes the rows. Use `disabled` to block activation. A row comparison
on `aria-disabled` can signal intent but cannot block a click.

The check follows stable local aliases such as `const current = pendingId`,
including chains that start from state, a prop or a hook value. Reassigning
an alias breaks that link. Object and tuple defaults such as
`const { pendingId = null, save } = useSave()` and
`const [pendingId = null, save] = useSave()` preserve the hook slot.

When two handwritten buttons compare distinct row IDs against the same
unresolved hook slot, each guard gets an `unanalyzable` advisory. Separate
calls to the same hook do not share a slot.

Unresolved wiring (such as a hook from an external package or a setter escaping
to an unresolved callee in a list component) routes through `options.unanalyzable`
instead of producing an ordinary finding.

## Options and defaults

This rule is off by default. Use the common `projects` or `scope` and
`include` / `exclude` filters, plus `options.unanalyzable` (`advise` | `report`
| `ignore`).

`options.unanalyzable` inherits top-level `unanalyzable` when configured and
otherwise defaults to `advise`.

The check runs at `max` effort. Selected parse failures report an incomplete
check with the file and parse error; a file with `no-mistakes-disable-file` is
skipped.

The async `check()` Node API and `analyzeProject()` check mode share the same
prepared fact pass and report as the CLI.

## Valid example

```tsx
// web/RowList.tsx
import { useState } from "react";

declare function saveRow(id: string): Promise<void>;

export function RowList({ rows }: { rows: { id: string; label: string }[] }) {
  const [pendingIds, setPendingIds] = useState<ReadonlySet<string>>(() => new Set());

  async function handleSave(id: string) {
    setPendingIds((prev) => new Set(prev).add(id));
    try {
      await saveRow(id);
    } finally {
      setPendingIds((prev) => {
        const next = new Set(prev);
        next.delete(id);
        return next;
      });
    }
  }

  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button disabled={pendingIds.has(row.id)} onClick={() => handleSave(row.id)}>
            {row.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
```

## Counterexample

```tsx
// web/RowList.tsx
import { useState } from "react";

declare function saveRow(id: string): Promise<void>;

export function RowList({ rows }: { rows: { id: string; label: string }[] }) {
  const [pendingId, setPendingId] = useState<string | null>(null);

  async function handleSave(id: string) {
    setPendingId(id);
    try {
      await saveRow(id);
    } finally {
      setPendingId(null);
    }
  }

  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button disabled={pendingId === row.id} onClick={() => handleSave(row.id)}>
            {row.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
```

## Fix

Choose one of:

- Track in-flight IDs in a per-key `Set` or `Record` (`pendingIds.has(row.id)`).
- Lock every row while any write is pending (`disabled={pendingId !== null}`,
  a handler early return `if (pendingId !== null) return`, or `useTransition`'s
  `isPending` when that same transition wraps the write).
- Move the `useState` into each mounted row component so rows do not share it.

A conditional clear alone still lets a second row overwrite the first ID and
re-enable the first button. Use one of the protections above.

## Suppression

Use `no-mistakes-disable-next-line` or `no-mistakes-disable-line` on the
reported guard line, or `no-mistakes-disable-file` for the whole file:

```tsx
<button
  // no-mistakes-disable-next-line react-no-shared-pending-id -- backend serializes requests
  disabled={pendingId === row.id}
  onClick={() => handleSave(row.id)}
>
  {row.label}
</button>
```

## Limits

Follows local `useState`, in-repo custom hooks, and parent-to-child prop wiring
in JS/TS/JSX/TSX files. Does not model external state stores, `useReducer`, or
imperative DOM locks. Both block and expression-bodied row components work.
A transition flag must belong to the starter wrapping the write. Reads can
precede the row assignment and only a subsequent clear can release it.

Unresolved hooks, escaping setters and opaque guarded actions go through
`options.unanalyzable`. To make a curried or delegated action traceable,
pass a local handler directly or use `onClick={() => save(row.id)}` with
a locally defined handler. A single awaited or returned call works too.
Pass the same row key to the child and the bound callback. The check follows
three child components and advises on deeper pending action forwarding.
Keep keys directly comparable in the guard, callback arguments and setter.
Opaque conversions, calls assigned to variables and multi-statement delegation
can produce advisories. Each comparison in a logical guard is checked, and
conditional cleanup cannot hide a separate unconditional release.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted and emits an analysis
warning stating the effective effort is `max`.
