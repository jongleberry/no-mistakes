import lock from "./frag.mts";

function inner() {
  return lock;
}

export function pick() {
  return inner();
}
