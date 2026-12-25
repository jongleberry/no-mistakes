// Neither the prop nor the replaced value is one of the strings a spec reads.
const shadowed = "shadowed-constant";

export function Plain({ shadowed, next }: { shadowed: string; next: string }) {
  let replaced = "replaced-first";
  replaced = next;
  return [<div data-testid={shadowed} />, <div data-testid={replaced} />];
}
