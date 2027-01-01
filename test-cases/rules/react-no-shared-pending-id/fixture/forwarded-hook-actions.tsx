interface Item {
  id: string;
  name: string;
}

interface RowActions {
  activeId: string | null;
  archive: (id: string) => Promise<void>;
}

export function ForwardedHookActions({
  item,
  actions,
}: {
  item: Item;
  actions: RowActions;
}) {
  const { activeId, archive } = actions;
  return (
    <button
      type="button"
      disabled={activeId === item.id}
      onClick={() => archive(item.id)}
    >
      Archive {item.name}
    </button>
  );
}
