// The element never gets the string that the second write replaces.
export function Drafted() {
  let id = "drafted-first";
  id = "drafted-final";
  return <div data-testid={id} />;
}
