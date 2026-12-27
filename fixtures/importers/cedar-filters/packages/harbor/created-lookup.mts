import { createRequire } from "node:module";

const load = createRequire(import.meta.url);
export const resolveCreated = (path: string) => load.resolve(path);
