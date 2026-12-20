import { createRequire } from "node:module";

export function load(base: string) {
  const req = createRequire(base);
  return req("#self");
}
