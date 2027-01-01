# `react-no-shared-pending-id`

Reports React lists that guard concurrent row actions with a single shared
`useState` value compared against each row's ID while an awaited write
overwrites and unconditionally clears that shared state.

## Why and when

Enable this check in React source that renders lists or tables with per-row
async mutations. When row A and row B share one scalar pending ID and each row
only disables itself when `pendingId === row.id`:

1. Clicking row A sets `pendingId` to `A`.
2. Row B stays enabled, so clicking row B overwrites `pendingId` to `B` and
   unlocks row A while A's write is still in flight.
3. When row A finishes, its unconditional cleanup clears `pendingId` to `null`
   and unlocks row B while B's write is still in flight.
4. Both rows can now send duplicate writes.

The rule resolves bindings, local custom hooks, and parent-to-child props
through semantic scope and the shared import graph. It never matches by
identifier name.

## What it catches

A definite finding requires all of these resolved through bindings:

- A row-specific guard (`disabled` or `aria-disabled`) comparing one scalar
  `useState` value against the row's own ID inside a list iteration (or across
  two or more distinct row IDs), with no global lock on the control or handler.
- A handler bound to that row that sets the same state to the row's ID before
  an awaited write (not a latest-only read such as `AbortController` or a
  GET/HEAD/OPTIONS `fetch`).
- An unconditional clear (`null`, `undefined`, `""`, or `() => null`) of that
  state that runs afterwards (for example in `finally`).

A row can come from an inline or named map callback, including destructured
parameters and local row bindings. A string property such as `row["id"]`
matches `row.id`. Dynamic keys, string conversions, template keys and table
`cell` renderers whose repetition cannot be verified get an `unanalyzable`
advisory. A fragment or keyed wrapper leaves the guard unchanged.

A combined busy flag can serialize the list through a hook object, tuple or
child prop. Any operand of `||` that locks the same pending state suffices.
An unrelated flag cannot establish that lock. The `aria-disabled` attribute
communicates state to assistive technology but leaves click handlers active.

The following patterns stay outside this finding:

- Per-key pending collections (`Set`, `ReadonlySet`, `Map`, `Record`, or array
  state, or state queried via `.has`, `.get`, `.includes`, or `[key]`).
- Lists that lock every row while anything is pending (`pendingId !== null`,
  `Boolean(pendingId)`, `!!pendingId`, a local alias holding one of those, a
  handler early return, or the pending flag of the transition wrapping the write).
- State that lives inside each mounted row component.
- Reads through the global `fetch` with a static read method or default GET,
  including latest-only searches, and simple helpers returning such a read.
- Conditional clears that check the state still holds the row's own ID (such as
  `prev => (prev === id ? null : prev)` or `if (ref.current === id) set(null)`).

The check follows stable local aliases such as `const current = pendingId`,
including chains that start from state, a prop or a hook value. Reassigning
an alias breaks that link. Object and tuple defaults such as
`const { pendingId = null, save } = useSave()` and
`const [pendingId = null, save] = useSave()` preserve the hook slot.

When two handwritten buttons compare distinct row IDs against the same
unresolved hook slot, each guard gets an `unanalyzable` advisory. Separate
calls to the same hook do not share a slot.

Unresolved wiring — such as a row guard driven by a hook from an external
package or a state setter passed to an unresolved callee in a list component —
is routed through `unanalyzable` (`advise` by default, or `report` / `ignore`)
rather than reported as an ordinary finding.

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

## Limits

The rule follows direct statements, try/finally blocks and callbacks passed
to a resolved React transition starter. An unrelated transition cannot lock
the action, even if its flag reaches the button through several child props.
The rule skips other nested callbacks and complex control flow. Conditional
cleanup neither proves a release nor hides a separate unconditional clear.
A conditional clear alone still lets B overwrite A.

An earlier clear does not release a later assignment. The rule checks the
first unconditional clear after that assignment and requires a potentially
mutating await between them. Proven reads can precede the assignment. An earlier write
instead suggests a post-write status indicator.

Row components can use block bodies or return JSX directly from an arrow.
Each comparison in a combined guard is checked against the action. A single
delegated call can be awaited or returned. When a parent binds the arguments,
the rule traces the guarded prop back to the same row value through up to
three child components. A fourth component receiving the pending state and
action gets an advisory. Unresolved argument or setter conversions also get
an advisory when the write and release match.

A missing action needs no verdict. A guarded action whose wiring is opaque,
such as a curried callback or a longer block that delegates the write,
goes through `unanalyzable`. An unresolved row receiving both the pending
state and its matching async action also gets an advisory.

For this check, an awaited operation inside that interval counts as a
potential write unless its binding and body establish a read. The check
cannot determine remote effects. A method called `get` or `resolve` can
mutate data. The helper exemption is limited to a single returned await of
global fetch with a simple URL and no options. A read mixed with another
operation does not exempt the handler.

A map guard must compare a key rooted in the callback parameter. Mapping
other data in a mounted card does not make its state shared. A disjunction
such as `busy || pending === row.id` locks all rows when `busy` proves the
global lock. A conjunction with the row comparison does not. Each hook call
owns separate state, even for two calls to the same hook. Opaque hook
returns and unresolved child actions go through `unanalyzable`.

This check tracks scalar `useState` values declared locally, returned by
in-repo custom hooks, or passed as props into child list/row components. It does
not trace external state stores (such as Redux or Zustand), `useReducer`, or
imperative DOM locking. Hooks imported from external packages and setters
passed to unresolved callees are surfaced through `unanalyzable` instead of
passed silently or flagged as definite defects.

Configuration, options, fix steps, suppression syntax, and effort behavior live
in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/react-no-shared-pending-id.md).
