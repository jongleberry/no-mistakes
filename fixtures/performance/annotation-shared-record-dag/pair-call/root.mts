import { read } from '@data-stores/psql'
import sql from 'sql-template-strings'
// Shared record nodes model repeated references, not distinct child objects.
const qa = sql`/* a */ SELECT 1`
const a0 = { x: qa, y: qa }
const a1 = { x: a0, y: a0 }
const a2 = { x: a1, y: a1 }
const a3 = { x: a2, y: a2 }
const a4 = { x: a3, y: a3 }
const a5 = { x: a4, y: a4 }
const a6 = { x: a5, y: a5 }
const a7 = { x: a6, y: a6 }
const a8 = { x: a7, y: a7 }
const a9 = { x: a8, y: a8 }
const a10 = { x: a9, y: a9 }
const a11 = { x: a10, y: a10 }
const a12 = { x: a11, y: a11 }
const a13 = { x: a12, y: a12 }
const a14 = { x: a13, y: a13 }
const a15 = { x: a14, y: a14 }
const a16 = { x: a15, y: a15 }
const a17 = { x: a16, y: a16 }
const a18 = { x: a17, y: a17 }
const a19 = { x: a18, y: a18 }
const a20 = { x: a19, y: a19 }
const a21 = { x: a20, y: a20 }
const a22 = { x: a21, y: a21 }
const a23 = { x: a22, y: a22 }
const a24 = { x: a23, y: a23 }
const qb = sql`/* b */ SELECT 2`
const b0 = { x: qb, y: qb }
const b1 = { x: b0, y: b0 }
const b2 = { x: b1, y: b1 }
const b3 = { x: b2, y: b2 }
const b4 = { x: b3, y: b3 }
const b5 = { x: b4, y: b4 }
const b6 = { x: b5, y: b5 }
const b7 = { x: b6, y: b6 }
const b8 = { x: b7, y: b7 }
const b9 = { x: b8, y: b8 }
const b10 = { x: b9, y: b9 }
const b11 = { x: b10, y: b10 }
const b12 = { x: b11, y: b11 }
const b13 = { x: b12, y: b12 }
const b14 = { x: b13, y: b13 }
const b15 = { x: b14, y: b14 }
const b16 = { x: b15, y: b15 }
const b17 = { x: b16, y: b16 }
const b18 = { x: b17, y: b17 }
const b19 = { x: b18, y: b18 }
const b20 = { x: b19, y: b19 }
const b21 = { x: b20, y: b20 }
const b22 = { x: b21, y: b21 }
const b23 = { x: b22, y: b22 }
const b24 = { x: b23, y: b23 }
function run(h: any) { read(h.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x) }
run(flag ? a24 : b24)
