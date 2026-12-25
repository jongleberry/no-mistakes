function rowId(name?: string) {
  if (!name) return "row-empty";
  return `row-${name}`;
}

export function Row({ name }: { name?: string }) {
  const id = rowId(name);
  return <div data-testid={id} />;
}
