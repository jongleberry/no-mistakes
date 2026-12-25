// The first element is rendered before the write, the second after it.
export function Early({ next }: { next: string }) {
  let id = "early-first";
  const first = <div data-testid={id} />;
  id = next;
  return [first, <div data-testid={id} />];
}
