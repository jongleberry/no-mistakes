import { useRowPending } from "@acme/row-actions";

interface Row {
  id: string;
  label: string;
}

export function PackageHookList({ rows }: { rows: Row[] }) {
  const { pendingId, runRow } = useRowPending();

  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button
            type="button"
            disabled={pendingId === row.id}
            onClick={() => runRow(row.id)}
          >
            {row.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
