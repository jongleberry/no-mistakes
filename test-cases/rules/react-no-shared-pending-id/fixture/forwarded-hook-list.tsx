import { ForwardedHookCard } from "./forwarded-hook-card";
import { useRowMutation } from "./use-row-mutation";

interface Item {
  id: string;
  name: string;
}

export function ForwardedHookList({ items }: { items: Item[] }) {
  const actions = useRowMutation();

  return (
    <ul>
      {items.map((item) => (
        <ForwardedHookCard key={item.id} item={item} actions={actions} />
      ))}
    </ul>
  );
}
