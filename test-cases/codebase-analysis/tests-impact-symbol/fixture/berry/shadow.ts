function local(Berry: number) {
  return null as unknown as typeof Berry;
}

import type { Berry } from ".";

function identity<Berry>(value: Berry): Berry {
  return value;
}
