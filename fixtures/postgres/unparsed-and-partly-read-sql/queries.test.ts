import { query } from '@example/db'
import { customSql } from '@example/sql'
import sql from 'sql-template-strings'

export async function queries(id: string, filter: string, statement: string) {
  // Read in full, and does not parse.
  await query('SELECT id FROM accounts WHERE')
  await query(sql`SELECT id FROM accounts WHERE id = ${id} AND`)
  // Read in part: it may parse at run time.
  await query(`SELECT id FROM accounts WHERE id = 1 ${filter}`)
  // The first statement was read in full and does not parse. The second was read in part.
  await query(`SELECT id FROM accounts WHERE; SELECT id FROM accounts ${filter}`)
  // Not read.
  await query(statement)
}

const PAGE = { tail: 'LIMIT 20' }
export function usePage(tail: string) {
  PAGE.tail = tail
}

export async function readInPart(all: boolean, filter: string) {
  await query(all ? 'SELECT id FROM accounts' : `SELECT id FROM accounts WHERE id = 1 ${PAGE.tail}`)
  await query(`SELECT id FROM accounts WHERE id = 1 ${PAGE.tail}`)
  await query(all ? 'SELECT id FROM accounts' : `SELECT id FROM accounts WHERE id = 1 ${filter}`)
}

export async function readInFull(all: boolean, id: string) {
  await query(all ? sql`SELECT id FROM accounts` : sql`SELECT id FROM accounts WHERE id = ${id} AND`)
  await query(all ? customSql`SELECT id FROM accounts` : customSql`SELECT id FROM accounts WHERE id = ${id} AND`)
}

function accountsSql() {
  return 'SELECT id FROM accounts WHERE'
}

export async function fromHelper() {
  await query(accountsSql())
}

export async function partialAndUnparsed(all: boolean, filter: string) {
  await query(all ? sql`SELECT id FROM accounts WHERE` : filter)
}
