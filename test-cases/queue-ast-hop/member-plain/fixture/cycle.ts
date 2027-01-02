import { read } from "./read";
export function getTags() { return read(); }
export const empty = new Set();
