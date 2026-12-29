import { tag as t, run } from "db";
import { a as h } from "lib";

function first() { return h(); }
function second() { h(); return t`SELECT 1`; }
function third() { const q = t`SELECT 2`; q.append(h()); return q; }
function fourth() { const q = t`SELECT 3`; q.append(h()); run(q); }
export const value = t`SELECT 4`;
export default t`SELECT 5`;
const chain = () => t`SELECT 6`.append(h()).append(t` LIMIT 1`);
function collect(out) { out.push(h(), t`SELECT 7`); }
function shadow(h) { return h(); }
function unused() { const xs = []; xs.push(h()); }
function replace() { let x = h(); x = t`SELECT 8`; return x; }
function unknown(x) { const q = t`SELECT 9`; q.append(x); return q; }
function local() { const x = h(); return t`SELECT ${x}`; }
function fluent() { const q = t`SELECT 10`; q.append(t` + 1`).append(h()); return q; }
const fragment = h();
export { fragment as part };
function replaced() { let q = t`SELECT 11`; q.append(h()); q = t`SELECT 12`; return q; }
function direct() { const q = t`SELECT 13`; return q.append(h()); }
function hidden(h) { const q = t`SELECT 14`; q.append(h()); return q; }
function ignored(t) { return t`SELECT 15`; }
function internal(out) { out = []; out.push(h()); }
function staticChain() { const q = t`SELECT 16`; q.append(t` + 1`); return q; }
