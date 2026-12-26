import { createRequire } from "node:module";
const load = createRequire(import.meta.url);
class Reader { data = load("./data.json"); }
export function makeReader() { return new Reader(); }
