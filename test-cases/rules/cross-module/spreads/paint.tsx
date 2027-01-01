export function Swatch({ tone: color = "red" }: { tone?: string }) {
  if (!color) return null;
  return <span title={color} />;
}
export const Label = (bag: { title: string }) => <b>{bag.title}</b>;
