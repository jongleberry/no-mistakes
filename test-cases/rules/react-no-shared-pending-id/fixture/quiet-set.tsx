import { useState } from "react";

interface Row {
  id: string;
  label: string;
}

declare function saveRow(id: string): Promise<void>;

export function SetPendingList({ rows }: { rows: Row[] }) {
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
          <button
            type="button"
            disabled={pendingIds.has(row.id)}
            onClick={() => handleSave(row.id)}
          >
            {row.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
