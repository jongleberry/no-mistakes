import { createRequire } from "node:module";
const req = createRequire(import.meta.filename);
const v = req("../src/m").other;
