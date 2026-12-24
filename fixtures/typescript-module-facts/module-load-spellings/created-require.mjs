import { createRequire } from "node:module";

const load = createRequire(import.meta.url);

export const total = load("./prices").price(1);
