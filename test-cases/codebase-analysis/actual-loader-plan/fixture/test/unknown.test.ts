import { createRequire } from "node:module";
declare function getBase(): string;
const load = createRequire(getBase());
const n = load("../src/m").other;
