import { tag as t, run } from "db";
import { a as h, b } from "lib";
function returned() { const q = t`SELECT 1`; return (q.append(h()), q); }
const r = t`SELECT 2`; const arrow = () => (r.append(h()), r);
function pushed(xs) { const q = t`SELECT 3`; xs.push((q.append(h()), q)); }
function nested() { return b(h()); }
function caught() { let q = t`SELECT 4`; try { q = h(); mayThrow(); q = t`SELECT 5`; } catch {} return q; }
let q = t`SELECT 6`;
export default (q = t`SELECT 8`, q.append(h()), q);
run("SELECT 7");
