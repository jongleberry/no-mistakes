import { createRequire } from "node:module";
const req = createRequire(__filename);
const v = req("../src/m").other;
