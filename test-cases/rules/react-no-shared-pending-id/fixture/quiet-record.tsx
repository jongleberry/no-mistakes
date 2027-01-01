import { useState } from "react";

interface Row {
  id: string;
  label: string;
}

declare function saveRow(id: string): Promise<void>;

export function RecordPendingList({ rows }: { rows: Row[] }) {
  const [pending, setPending] = useState<Record<string, boolean>>({});

  async function handleSave(id: string) {
    setPending((prev) => ({ ...prev, [id]: true }));
    try {
      await saveRow(id);
    } finally {
      setPending((prev) => ({ ...prev, [id]: false }));
    }
  }

  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button
            type="button"
            disabled={Boolean(pending[row.id])}
            onClick={() => handleSave(row.id)}
          >
            {row.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
