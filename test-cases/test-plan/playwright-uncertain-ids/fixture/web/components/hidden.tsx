import { HIDDEN } from "./ids";

const KEY = "save";

// Another member is written, so what this key gives is not certain.
export function Hidden() {
  const id = HIDDEN[KEY];
  return <div data-testid={id} />;
}
