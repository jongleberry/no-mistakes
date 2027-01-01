import { useState } from "react";

interface Row {
  id: string;
  label: string;
}

declare function saveRow(id: string): Promise<void>;

export function ConditionalClearList({ rows }: { rows: Row[] }) {
  const [pendingId, setPendingId] = useState<string | null>(null);

  async function handleSave(id: string) {
    setPendingId(id);
    try {
      await saveRow(id);
    } finally {
      setPendingId((prev) => (prev === id ? null : prev));
    }
  }

  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button
            type="button"
            disabled={pendingId === row.id}
            onClick={() => handleSave(row.id)}
          >
            {row.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
