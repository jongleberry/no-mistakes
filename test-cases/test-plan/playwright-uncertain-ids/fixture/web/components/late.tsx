// The first write always runs, so the fallback after it still counts.
export function Late({ next }: { next?: string }) {
  let id;
  id = next;
  if (!id) id = "late-fallback";
  return <div data-testid={id} />;
}
