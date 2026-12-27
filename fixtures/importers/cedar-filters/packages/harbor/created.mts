import { createRequire } from "node:module";

const load = createRequire(import.meta.url);
export const openCreated = (path: string) => load(path);
