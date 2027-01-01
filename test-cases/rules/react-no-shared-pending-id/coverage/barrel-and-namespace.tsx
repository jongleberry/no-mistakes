import * as React from "react";
import { memo, useState } from "react";
import * as Hooks from "./hooks/barrel";
import { RawNs } from "./hooks/ns-barrel";
import { readOnlyFetch } from "./hooks/raw";

interface Item {
  id: string;
  label: string;
}

export const MemoTupleList = memo(function MemoTupleList({ items }: { items: Item[] }) {
  const [id, run] = Hooks.useReexportedTuple();
  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <button
            type="button"
            aria-disabled={id === item.id}
            onClick={() => void run(item.id)}
          >
            {item.label}
          </button>
        </li>
      ))}
    </ul>
  );
});

export const ForwardNsList = React.forwardRef(function ForwardNsList(
  { items }: { items: Item[] },
  _ref: React.ForwardedRef<HTMLUListElement>,
) {
  const h = RawNs.default();
  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <button
            type="button"
            disabled={h.isBusy || h.id === item.id}
            onClick={() => h.run(item.id)}
          >
            {item.label}
          </button>
        </li>
      ))}
    </ul>
  );
});

export function OpaqueHookList({ items }: { items: Item[] }) {
  const { id } = Hooks.useOpaqueHook();
  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <button type="button" disabled={id === item.id} onClick={() => {}}>
            {item.label}
          </button>
        </li>
      ))}
    </ul>
  );
}

export function ReadOnlyHelperList({ items }: { items: Item[] }) {
  const [busy, setBusy] = useState<string | null>(null);
  async function load(id: string) {
    setBusy(id);
    try {
      await readOnlyFetch(id);
    } finally {
      setBusy(null);
    }
  }
  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <button type="button" disabled={busy === item.id} onClick={() => load(item.id)}>
            {item.label}
          </button>
        </li>
      ))}
    </ul>
  );
}

export function WriteHelperList({ items }: { items: Item[] }) {
  const [busy, setBusy] = useState<string | null>(null);
  async function save(id: string) {
    setBusy(id);
    try {
      await Hooks.writeFetch(id);
    } finally {
      setBusy(null);
    }
  }
  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <button type="button" disabled={busy === item.id} onClick={() => save(item.id)}>
            {item.label}
          </button>
        </li>
      ))}
    </ul>
  );
}

export function AliasedHookList({ items }: { items: Item[] }) {
  const { target, mutate } = Hooks.useAliasedHook();
  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <button type="button" disabled={target === item.id} onClick={() => mutate(item.id)}>
            {item.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
