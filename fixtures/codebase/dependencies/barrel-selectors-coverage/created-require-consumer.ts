import { createRequire } from "node:module";
import { alpha } from "./barrel";

const requireFromHere = createRequire(import.meta.url);
export const loaded = [
  alpha,
  requireFromHere("./barrel"),
  requireFromHere("./alpha"),
  requireFromHere("node:path"),
];
