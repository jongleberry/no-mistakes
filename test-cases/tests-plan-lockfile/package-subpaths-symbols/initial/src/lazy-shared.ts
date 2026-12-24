import { lazyMini } from "./lazy-barrel";

export function lazyShared() {
  return lazyMini();
}

export const load = () => import("zod/v4");
