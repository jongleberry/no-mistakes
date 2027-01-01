interface RecordEntry {
  id: string;
  title: string;
}

export function ChildTable({
  entries,
  active,
  onRemove,
}: {
  entries: RecordEntry[];
  active: string | null;
  onRemove: (id: string) => void;
}) {
  return (
    <ul>
      {entries.map((entry) => (
        <li key={entry.id}>
          <button
            type="button"
            disabled={active === entry.id}
            onClick={() => onRemove(entry.id)}
          >
            {entry.title}
          </button>
        </li>
      ))}
    </ul>
  );
}
