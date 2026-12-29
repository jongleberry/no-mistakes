import { tag as t, run } from "db";
import { a as h, b as k } from "lib";
import * as lib from "lib";

function branch(c) { let q = t`SELECT 1`; q.append(h()); if (c) q = t`SELECT 2`; return q; }
function either(c) { let q; if (c) q = h(); else q = t`SELECT 2`; return q; }
function closure() { let q = t`SELECT 3`; const never = () => { q = h(); }; return q; }
run`SELECT 4 ${h()}`;
function alias() { const q = t`SELECT 5`; const a = q; a.append(h()); return q; }
export const exposed = t`SELECT 6`;
exposed.append(h());
function choice(flag) { return flag ? t`SELECT 7` : t`SELECT 8`; }
async function pending() { return await h(); }
function qualified() { return lib.a(); }
function logical(c) { let q = h(); if (c) q ||= k(); return q; }
function fallback() { let q = h(); q ??= k(); return q; }
function compound() { let q = h(); q += k(); return q; }
function destructure(c, xs) { let q = h(); if (c) [q] = xs; return q; }
function loop(xs) { let q = h(); for (const x of xs) q = k(); return q; }
function cases(c) { let q = h(); switch (c) { case 1: q = k(); } return q; }
function attempt() { let q = h(); try { q = k(); } catch {} return q; }
function callback(xs) { const q = t`SELECT 9`; xs.forEach(() => q.append(h())); return q; }
function push(xs, flag) { xs.push(flag ? h() : k()); }
function wrapped() { return wrap(h()); }
function shadow(lib) { return lib.a(); }
function overwritten() { let q = h(); q = k(); return q; }
function both(c) { let q = h(); if (c) q = k(); else q = t`SELECT 10`; return q; }
function also(flag) { let q = h(); if (flag) q = k(); return q; }
function stopped(flag) { let q = h(); if (flag) { q = k(); return q; } return q; }
function unused() { const q = t`SELECT 11`; const never = () => q.append(h()); return q; }
function localAlias() { const q = t`SELECT 12`; let a = q; a = t`SELECT 13`; a.append(h()); return q; }
const shared = t`SELECT 14`;
export { shared };
shared.append(k());
run`SELECT 15`;
run("SELECT 16");
function simple(flag) { return flag && h(); }
function nested() { return t`SELECT 17`.append(h() + k()); }
function interpolated() { return `(${h()})`; }
function rightmost() { return (h(), k()); }
function mixed(flag) { let x; if (flag) x = h(); return x; }
function append(flag) { const q = t`SELECT 18`; if (flag) q.append(h()); return q; }
function staticAlias() { const q = t`SELECT 19`; const a = q; a.append(t` + 1`); return q; }
let late = t`SELECT 20`;
export default late;
late.append(h());
late = t`SELECT 21`;
