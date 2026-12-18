import { query } from '@example/db'

declare const id: number
declare function tableNameFor(meta: string): string
declare function lookup(): { voteTable: string; live?: boolean }[]

const BASE = [
  { voteTable: 'a_votes', entityIdColumn: 'a_id', live: true },
  { voteTable: 'b_votes', entityIdColumn: 'b_id', live: false },
] as const

// A: a plain closed loop reports one finding per member; so must a derived set.
const PLAIN = [{ table: 'a_votes', column: 'a_id' }, { table: 'b_votes', column: 'b_id' }] as const
for (const { table, column } of PLAIN) await query(`SELECT old.id FROM ${table} old WHERE old.${column} = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
const DERIVED = [...BASE.map(c => ({ table: c.voteTable, column: c.entityIdColumn }))]
for (const { table, column } of DERIVED) await query(`SELECT old.id FROM ${table} old WHERE old.${column} = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
for (const row of DERIVED) await query(`SELECT old.id FROM ${row.table} old WHERE old.${row.column} = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])

// A: callbacks that destructure their element are evaluated, so each member is named.
const TUPLES = [['a_votes', 'a_id'], ['b_votes', 'b_id']] as const
const FROM_TUPLES = [...TUPLES.map(([table, column]) => ({ table, column }))]
for (const { table, column } of FROM_TUPLES) await query(`SELECT old.id FROM ${table} old WHERE old.${column} = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
const FROM_OBJECTS = [...BASE.map(({ voteTable, entityIdColumn }) => ({ table: voteTable, column: entityIdColumn }))]
for (const { table, column } of FROM_OBJECTS) await query(`SELECT old.id FROM ${table} old WHERE old.${column} = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
// Control: a default in the pattern is not a closed value, and the callback is named.
const DEFAULTED = [...TUPLES.map(([table, column = 'id']) => ({ table, column }))]
for (const { table, column } of DEFAULTED) await query(`SELECT old.id FROM ${table} old WHERE old.${column} = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])

// B: a rejected callback is named, whatever shape rejects it.
const CALL_BASE = [{ voteTable: 'a_votes', entityIdColumn: 'a_id' }] as const
const CALLED = [...CALL_BASE.map(c => ({ table: tableNameFor(c.voteTable), column: c.entityIdColumn }))]
for (const { table, column } of CALLED) await query(`SELECT old.id FROM ${table} old WHERE old.${column} = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
const NULL_BASE = [{ voteTable: 'a_votes', entityIdColumn: 'a_id', live: true }] as const
const NULLISH = [...NULL_BASE.map(c => ({ table: c.voteTable, column: c.entityIdColumn, live: c.live ?? false }))]
for (const { table, column } of NULLISH) await query(`SELECT old.id FROM ${table} old WHERE old.${column} = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
const FAMILIES = { a: 1, b: 2 }
const KEYED = [...Object.keys(FAMILIES).flatMap(k => [{ table: `${k}_votes` }])]
for (const { table } of KEYED) await query(`SELECT old.id FROM ${table} old ORDER BY old.id LIMIT 10 OFFSET 1`)

// B: a callback is named even when its receiver is the part that is open.
const OPEN_FAMILIES: Record<string, number> = { a: 1 }
const OPEN = [...(Object.keys(OPEN_FAMILIES) as string[]).flatMap(k => [{ table: `${k}_votes` }])]
for (const { table } of OPEN) await query(`SELECT old.id FROM ${table} old ORDER BY old.id LIMIT 10 OFFSET 1`)

// C: a conditional on the narrowed find key is decided per member.
const T = [{ table: 'a_votes', col: 'a_id' }, { table: 'b_votes', col: 'b_id' }] as const
export async function r1(voteTable: string) {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  const { table, col } = config
  await query(`SELECT old.id FROM ${table} old WHERE old.${col} = $1
     ${voteTable === 'a_votes' ? 'AND old.deferred_at IS NULL' : ''}
     ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
}
export async function r2(voteTable: string) {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  const { table, col } = config
  await query(`SELECT old.id FROM ${table} old WHERE old.${col} = $1
     ${table === 'a_votes' ? 'AND old.deferred_at IS NULL' : ''}
     ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
}

// C: after the find narrows the key, a mismatch against another literal abstains nowhere.
export async function r3(voteTable: string) {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  const { table } = config
  await query(`SELECT old.id FROM ${table} old WHERE old.id = $1
     ${voteTable !== 'a_votes' ? 'AND old.deferred_at IS NULL' : ''}
     ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
}
// Control: a reassigned key proves nothing about the found row, so the conditional stays open.
// (Assignments are matched by name across the file, so this key has a name of its own.)
export async function r4(rewrittenTable: string) {
  const config = T.find(c => c.table === rewrittenTable)
  if (!config) throw new RangeError(rewrittenTable)
  rewrittenTable = 'b_votes'
  const { table } = config
  await query(`SELECT old.id FROM ${table} old WHERE old.id = $1 ORDER BY old.id LIMIT 10
     ${rewrittenTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// D: a pure .map(...).join(literal) over a closed array is one closed string.
const REFS = [['memberships', 'id'], ['membership_changes', 'membership_id']] as const
const pred = REFS.map(([o, c]) => `NOT EXISTS (SELECT 1 FROM ${o} WHERE ${c} = t.id)`).join(' AND ')
await query(`SELECT t.id FROM ids t WHERE t.id = ANY($1) AND ${pred} ORDER BY t.id LIMIT 10 OFFSET 1`, [[id]])
// Control: a callback that is not closed leaves the joined string open, and the SQL unanalyzable.
const IMPURE_REFS = [['memberships', 'id']] as const
const IMPURE = IMPURE_REFS.map(([o, c]) => `NOT EXISTS (SELECT 1 FROM ${tableNameFor(o)} WHERE ${c} = t.id)`).join(' AND ')
await query(`SELECT t.id FROM ids t WHERE t.id = ANY($1) AND ${IMPURE} ORDER BY t.id LIMIT 10 OFFSET 1`, [[id]])

// D: the finding exists only because the joined text is spliced in.
const STEPS = ['1'] as const
const tail = STEPS.map(n => `OFFSET ${n}`).join(' ')
await query(`SELECT t.id FROM ids t WHERE t.id = ANY($1) ORDER BY t.id LIMIT 10 ${tail}`, [[id]])
// Control: a closed array past 64 members is not evaluated, so its joined text stays open.
const WIDE = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '10', '11', '12', '13', '14', '15', '16', '17', '18', '19', '20', '21', '22', '23', '24', '25', '26', '27', '28', '29', '30', '31', '32', '33', '34', '35', '36', '37', '38', '39', '40', '41', '42', '43', '44', '45', '46', '47', '48', '49', '50', '51', '52', '53', '54', '55', '56', '57', '58', '59', '60', '61', '62', '63', '64'] as const
const wideTail = WIDE.map(n => `t.id <> ${n}`).join(' AND ')
await query(`SELECT t.id FROM ids t WHERE t.id = ANY($1) AND ${wideTail} ORDER BY t.id LIMIT 10 OFFSET 1`, [[id]])

// C controls. Each conditional is true for no member, so a wrongly applied alias would hide the OFFSET.
// The find and its guard sit in a nested block; the read is outside it.
export async function c1(voteTable: string, flag: boolean) {
  if (flag) {
    const config = T.find(c => c.table === voteTable)
    if (!config) throw new RangeError(voteTable)
  }
  await query(`SELECT old.id FROM a_votes old WHERE old.id = $1 ORDER BY old.id LIMIT 10
     ${voteTable === 'zzz' ? 'OFFSET 1' : ''}`, [id])
}
// A parameter of the same name shadows the key after the guard.
export async function c2(voteTable: string) {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  const read = async (voteTable: string) =>
    query(`SELECT old.id FROM a_votes old WHERE old.id = $1 ORDER BY old.id LIMIT 10
     ${voteTable === 'zzz' ? 'OFFSET 1' : ''}`, [id])
  await read('b_votes')
}
// A block-scoped constant of the same name shadows the key after the guard.
export async function c3(voteTable: string) {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  {
    const voteTable = 'a_votes'
    await query(`SELECT old.id FROM a_votes old WHERE old.id = $1 ORDER BY old.id LIMIT 10
     ${voteTable === 'zzz' ? 'OFFSET 1' : ''}`, [id])
  }
}
// A second `var` initializer writes the key after the guard.
export async function c4(input: string) {
  var kept = input
  const config = T.find(c => c.table === kept)
  if (!config) throw new RangeError(kept)
  var kept = 'b_votes'
  await query(`SELECT old.id FROM ${config.table} old WHERE old.id = $1 ORDER BY old.id LIMIT 10
     ${kept === 'zzz' ? 'OFFSET 1' : ''}`, [id])
}
// A function declaration below the guard can run before it.
export async function c5(hoisted: string) {
  await read()
  const config = T.find(c => c.table === hoisted)
  if (!config) throw new RangeError(hoisted)
  async function read() {
    await query(`SELECT old.id FROM a_votes old WHERE old.id = $1 ORDER BY old.id LIMIT 10
     ${hoisted === 'zzz' ? 'OFFSET 1' : ''}`, [id])
  }
}
// Two finds on one key pair it with neither result alone.
const U = [{ table: 'b_votes' }, { table: 'a_votes' }] as const
export async function c6(shared: string) {
  const first = T.find(c => c.table === shared)
  if (!first) throw new RangeError(shared)
  const second = U.find(c => c.table === shared)
  if (!second) throw new RangeError(shared)
  await query(`SELECT old.id FROM ${second.table} old WHERE old.id = $1 ORDER BY old.id LIMIT 10
     ${shared === 'zzz' ? 'OFFSET 1' : ''}`, [id])
}
// A callback that reads only fields of the found row still expands them per member.
export async function c7(voteTable: string) {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  const { table } = config
  const read = () => query(`SELECT old.id FROM ${table} old WHERE old.id = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
  await read()
}
// A literal-union parameter keeps its own table choices when it is also a find key.
export async function c8(voteTable: 'a_votes' | 'b_votes') {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  await query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
}
// Sibling functions that each find on a parameter of the same name expand independently.
export async function c9(voteTable: string) {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  await query(`SELECT old.id FROM ${config.table} old WHERE old.id = $1 ORDER BY old.id LIMIT 10 OFFSET 1`, [id])
}
// A receiver whose own name contains "callback" still gets the callback named.
const callbackRows: Record<string, number> = { a: 1 }
const NAMED = [...(Object.keys(callbackRows) as string[]).flatMap(k => [{ table: `${k}_votes` }])]
for (const { table } of NAMED) await query(`SELECT old.id FROM ${table} old ORDER BY old.id LIMIT 10 OFFSET 1`)
// A thrown element can be written by its catch, so the joined text stays open.
const THROWN = [{ table: 'a_votes' }] as const
try { THROWN.map(row => { throw row }).join(',') } catch (row: any) { row.table = 'b_votes' }
const THROWN_FROM = THROWN.map(row => `${row.table}`).join(', ')
await query(`SELECT t.id FROM ${THROWN_FROM} t ORDER BY t.id LIMIT 10 OFFSET 1`)
// A wrapped update writes the key, so its conditional is not decided per member.
export async function c10(wrappedTable: string) {
  const config = T.find(c => c.table === wrappedTable)
  if (!config) throw new RangeError(wrappedTable)
  ;(wrappedTable as any)++
  await query(`SELECT old.id FROM ${config.table} old WHERE old.id = $1 ORDER BY old.id LIMIT 10
     ${wrappedTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}
