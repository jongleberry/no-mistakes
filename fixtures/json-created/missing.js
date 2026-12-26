import { createRequire } from "node:module";
const load = createRequire(import.meta.url); load("./absent.json");
