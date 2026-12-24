import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

export const checkout = (items) => require("./price").total(items);
