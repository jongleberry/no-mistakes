export function Getter({ getId }: { getId?: () => string }) {
  let id;
  id = getId;
  if (!id) id = () => "getter-fallback";
  return <div data-testid={id()} />;
}
