// An empty list writes nothing, so the first string stays.
export function Looped({ ids }: { ids: string[] }) {
  let id = "looped-none";
  for (id of ids) if (id.startsWith("looped-")) break;
  return <div data-testid={id} />;
}
