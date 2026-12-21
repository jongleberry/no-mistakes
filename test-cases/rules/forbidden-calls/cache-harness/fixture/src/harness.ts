import { cache, clock } from "./runtime";

export function prepareColdRead(key: string) {
  clock.freeze();
  cache.evict(key);
}
