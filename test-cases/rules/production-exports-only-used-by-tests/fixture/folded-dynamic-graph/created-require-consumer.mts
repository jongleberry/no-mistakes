import { createRequire } from "node:module";

const requireFromHere = createRequire(import.meta.url);
requireFromHere("./target.mts");
