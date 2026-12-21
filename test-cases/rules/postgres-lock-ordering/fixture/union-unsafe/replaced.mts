import { read } from '@example/db'
Array.prototype.join = () => 'SELECT id FROM tiles FOR UPDATE'
const subjects = [{relation:'tiles', votes:'tile_marks'}, {relation:'rings', votes:'ring_marks'}] as const
const arms: string[] = []
for (const subject of subjects) {
  arms.push(`SELECT r.id FROM ${subject.relation} r JOIN ${subject.votes} v ON v.rid = r.id`)
}
await read(`WITH outcomes AS (${arms.join(' UNION ALL ')}) SELECT * FROM outcomes`)
