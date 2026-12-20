import { guarded, waited, returned, safe, before, other, tables, projected as run, explicit, untouched, type types } from './provider'

const row: { table: string } = tables[0]
before(tables[0].table)
row.table = 'c_votes'
other(tables[1].table)
run(tables[0].table)
explicit(tables[0].table)

const safe: (typeof types)[number]['table'] = 'a_votes'
untouched(safe)

// A local copy and an unrelated assignment do not write through the import.
const [first] = tables
let copy = { ...first, table: String(first.table) }
copy = { table: 'c_votes' }
console.log(copy.table)
other(first.table)
guarded(tables[0].table)
await waited(tables[0].table)
returned(tables[0].table)
safe(tables[1].table)
