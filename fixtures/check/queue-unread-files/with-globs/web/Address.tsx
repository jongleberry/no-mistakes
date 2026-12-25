export function Address({ lines }: { lines: string[] }) {
  return <address>{lines.join(", ")</address>;
}
