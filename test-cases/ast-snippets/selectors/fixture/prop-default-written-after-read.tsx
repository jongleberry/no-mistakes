export function Row({ id = "row", compact }: { id?: string; compact?: boolean }) {
  if (!compact) return <li data-testid={id}>Full</li>;
  id = "row-compact";
  return <li data-testid={id}>Compact</li>;
}
