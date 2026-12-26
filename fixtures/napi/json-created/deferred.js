import { createRequire } from "node:module";
const load = createRequire(import.meta.url);
const callbacks = [() => load("./data.json")];
