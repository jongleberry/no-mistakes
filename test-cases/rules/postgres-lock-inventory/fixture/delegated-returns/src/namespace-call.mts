import * as fragments from "./frag.mts";

function inner() {
  return fragments.ACTIVE_LOCKED;
}

export function pick() {
  return inner();
}
