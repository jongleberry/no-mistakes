import { useState, useTransition } from "react";

interface Row {
  id: string;
  label: string;
}

declare function saveRow(id: string): Promise<void>;

export function TransitionLockList({ rows }: { rows: Row[] }) {
  const [pendingId, setPendingId] = useState<string | null>(null);
  const [isPending, startTransition] = useTransition();

  function handleSave(id: string) {
    setPendingId(id);
    startTransition(async () => {
      try {
        await saveRow(id);
      } finally {
        setPendingId(null);
      }
    });
  }

  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button
            type="button"
            disabled={isPending || pendingId === row.id}
            onClick={() => handleSave(row.id)}
          >
            {row.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
