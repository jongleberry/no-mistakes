import { ACTIVE_LOCKED as lock } from "./frag.mts";

function inner() {
  return lock;
}

export function pick() {
  return inner();
}
