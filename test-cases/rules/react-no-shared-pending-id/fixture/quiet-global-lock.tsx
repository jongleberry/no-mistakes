import { useState } from "react";

interface Row {
  id: string;
  label: string;
}

declare function saveRow(id: string): Promise<void>;

export function GlobalLockList({ rows }: { rows: Row[] }) {
  const [pendingId, setPendingId] = useState<string | null>(null);
  const busy = pendingId !== null;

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
          <button
            type="button"
            disabled={busy}
            onClick={() => handleSave(row.id)}
          >
            {pendingId === row.id ? "Saving..." : row.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
