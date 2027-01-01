import data from "json-pkg/data";
import { createRequire } from "node:module";
const req = createRequire(import.meta.url);
const plain = req("suffix-pkg/plain");
export { data, plain };
