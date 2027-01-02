import { useRowMutation } from "./use-row-mutation";

interface Item {
  id: string;
  name: string;
}

export function CustomHookList({ items }: { items: Item[] }) {
  const { activeId, archive } = useRowMutation();

  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <button
            type="button"
            disabled={activeId === item.id}
            onClick={() => archive(item.id)}
          >
            {item.name}
          </button>
        </li>
      ))}
    </ul>
  );
}
