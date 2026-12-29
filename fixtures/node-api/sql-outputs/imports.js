import d from "lib";
import { a as other } from "elsewhere";
import { tag } from "db";

const marker = "λ";
export const sqlValue = tag`SELECT ${marker}`;
export const part = d();
function mismatch() { return other(); }
function reset(next) { let x = d(); [x] = next; return x; }
function discard() { const q = tag`SELECT 1`; d(); return q; }
function partial(x) { return tag`SELECT 2`.append(x); }
