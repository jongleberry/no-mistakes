import { ACTIVE_LOCKED } from "./frag.mts";

function inner() {
  return ACTIVE_LOCKED;
}

export function pick() {
  return inner();
}
