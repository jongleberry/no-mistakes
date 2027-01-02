interface Row {
  id: string;
  label: string;
}

export function QuietParentTransitionTable({
  rows,
  pendingId,
  isPending,
  onRun,
}: {
  rows: Row[];
  pendingId: string | null;
  isPending: boolean;
  onRun: (id: string) => void;
}) {
  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button
            type="button"
            disabled={isPending || pendingId === row.id}
            onClick={() => onRun(row.id)}
          >
            {row.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
