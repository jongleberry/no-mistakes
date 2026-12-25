// The element gets `appended-first-<name>`.
export function Appended({ name }: { name: string }) {
  let id = "appended-first";
  id += `-${name}`;
  return <div data-testid={id} />;
}
