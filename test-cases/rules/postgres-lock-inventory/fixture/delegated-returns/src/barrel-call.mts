import { ACTIVE_LOCKED } from "./barrel.mts";

function inner() {
  return ACTIVE_LOCKED;
}

export function pick() {
  return inner();
}
