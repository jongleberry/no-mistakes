import { ForwardedHookActions } from "./forwarded-hook-actions";

interface Item {
  id: string;
  name: string;
}

interface RowActions {
  activeId: string | null;
  archive: (id: string) => Promise<void>;
}

export function ForwardedHookCard({
  item,
  actions,
}: {
  item: Item;
  actions: RowActions;
}) {
  return (
    <li>
      <span>{item.name}</span>
      <ForwardedHookActions item={item} actions={actions} />
    </li>
  );
}
