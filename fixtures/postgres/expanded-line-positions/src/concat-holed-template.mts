import sql from 'sql-template-strings'
import type { TxQuery } from '@db/client'

const TABLE = 'rooms'
const EXTRA = `
WHERE active = true
  AND archived_at IS NULL`
const EXTRA_QUIET = `
ORDER BY id`

// Left operand: multi-line holed template as a const initializer
const LEFT_CONST = `SELECT id
FROM ${TABLE}
OFFSET 5` + ' '
const LEFT_CONST_QUIET = `SELECT id
FROM ${TABLE}
ORDER BY id` + ' '

// Right operand: multi-line holed template as a const initializer
const RIGHT_CONST = 'SELECT id\n' + `FROM ${TABLE}
WHERE id > 0
OFFSET 5`
const RIGHT_CONST_QUIET = 'SELECT id\n' + `FROM ${TABLE}
WHERE id > 0
ORDER BY id`

export function leftConst(query: TxQuery) {
  return query(LEFT_CONST)
}
export function leftConstQuiet(query: TxQuery) {
  return query(LEFT_CONST_QUIET)
}
export function rightConst(query: TxQuery) {
  return query(RIGHT_CONST)
}
export function rightConstQuiet(query: TxQuery) {
  return query(RIGHT_CONST_QUIET)
}

// Left and right operands as direct query() arguments
export function leftArg(query: TxQuery) {
  return query(`SELECT id
FROM ${TABLE}
OFFSET 5` + ' ')
}
export function leftArgQuiet(query: TxQuery) {
  return query(`SELECT id
FROM ${TABLE}
ORDER BY id` + ' ')
}
export function rightArg(query: TxQuery) {
  return query('SELECT id\n' + `FROM ${TABLE}
WHERE id > 0
OFFSET 5`)
}
export function rightArgQuiet(query: TxQuery) {
  return query('SELECT id\n' + `FROM ${TABLE}
WHERE id > 0
ORDER BY id`)
}

// .append() fragment that is a + concatenation with a multi-line holed template
export function appendConcat(query: TxQuery) {
  const q = sql`SELECT id `
  q.append(`FROM ${TABLE}
WHERE id > 0
OFFSET 5` + ' ')
  return query(q)
}
export function appendConcatQuiet(query: TxQuery) {
  const q = sql`SELECT id `
  q.append(`FROM ${TABLE}
WHERE id > 0
ORDER BY id` + ' ')
  return query(q)
}

// Multi-line template with a multi-line constant hole and a written OFFSET line after it
export function templateWithMultilineHole(query: TxQuery) {
  return query(`SELECT id
FROM rooms ${EXTRA}` + '\nOFFSET 5')
}
export function templateWithMultilineHoleQuiet(query: TxQuery) {
  return query(`SELECT id
FROM rooms ${EXTRA_QUIET}` + '\nLIMIT 5')
}
