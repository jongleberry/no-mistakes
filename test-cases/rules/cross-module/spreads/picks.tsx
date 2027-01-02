declare const incoming: Record<string, string>;
function Stamp({ ink }: { ink?: string }) {
  const shade = ink ?? "blue";
  return <i title={shade} />;
}
const Leaf = (bag: object) => <b {...bag} />;
function Relay(bag: object) {
  const title = "stamp";
  return <Leaf title={title} {...bag} />;
}
export const sample = <>
  <Stamp {...incoming} />
  <Relay data-testid="old" />
  <Leaf {...incoming} />
</>;
