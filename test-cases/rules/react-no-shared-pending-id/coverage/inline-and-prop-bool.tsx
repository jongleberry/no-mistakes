import { useState } from "react";
import { PropBoolRow, PropBoolRowDirect } from "./prop-bool-row";

interface Row {
  id: string;
  label: string;
}

declare function saveRow(id: string): Promise<void>;
declare function ExternalControl(props: { onReset: (v: string | null) => void }): JSX.Element;

export function PropBoolQuietParent({ rows }: { rows: Row[] }) {
  const [busy, setBusy] = useState<string | null>(null);
  async function run(id: string) {
    setBusy(id);
    try {
      await saveRow(id);
    } finally {
      setBusy(null);
    }
  }
  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <PropBoolRow
            isAnyBusy={Boolean(busy)}
            isRowBusy={busy === row.id}
            onAction={() => run(row.id)}
          />
        </li>
      ))}
    </ul>
  );
}

export function PropBoolBadParent({ rows }: { rows: Row[] }) {
  const [busy, setBusy] = useState<string | null>(null);
  async function run(id: string) {
    setBusy(id);
    try {
      await saveRow(id);
    } finally {
      setBusy(null);
    }
  }
  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <PropBoolRowDirect isRowBusy={busy === row.id} onAction={() => run(row.id)} />
        </li>
      ))}
    </ul>
  );
}

export function InlineAndAliasList({ rows }: { rows: Row[] }) {
  const [busyArrow, setBusyArrow] = useState<string | null>(null);
  const [busyFn, setBusyFn] = useState<string | null>(null);
  return (
    <ul>
      {rows.map((row) => {
        const isCurrent = row.id === busyArrow;
        return (
          <li key={row.id}>
            <button
              type="button"
              disabled={isCurrent}
              onClick={async () => {
                setBusyArrow(row.id);
                try {
                  await saveRow(row.id);
                } finally {
                  setBusyArrow(null);
                }
              }}
            >
              Arrow
            </button>
            <button
              type="button"
              disabled={busyFn === row.id}
              onClick={async function () {
                setBusyFn(row.id);
                try {
                  await saveRow(row.id);
                } finally {
                  setBusyFn(null);
                }
              }}
            >
              Fn
            </button>
          </li>
        );
      })}
    </ul>
  );
}

export function DistinctLiteralsWithoutMap() {
  const [busy, setBusy] = useState<string | null>(null);
  async function save(id: string) {
    setBusy(id);
    try {
      await saveRow(id);
    } finally {
      setBusy(null);
    }
  }
  return (
    <div>
      <button type="button" disabled={busy === "alpha"} onClick={() => save("alpha")}>
        Alpha
      </button>
      <button type="button" disabled={busy === "beta"} onClick={() => save("beta")}>
        Beta
      </button>
    </div>
  );
}

export function EscapingSetterList({ rows }: { rows: Row[] }) {
  const [busy, setBusy] = useState<string | null>(null);
  return (
    <div>
      <ExternalControl onReset={setBusy} />
      <ul>
        {rows.map((row) => (
          <li key={row.id}>
            <button type="button" disabled={busy === row.id} onClick={() => {}}>
              {row.label}
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
