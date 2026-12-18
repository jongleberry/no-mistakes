import { query } from '@example/db'

const guardedTables = ['a_votes', 'b_votes'] as const

for (const table of guardedTables) {
  if (table === 'a_votes') query(`SELECT 1 FROM ${table}`)
}

function afterReturn(table: (typeof guardedTables)[number]) {
  if (table === 'a_votes') return
  query(`SELECT 1 FROM ${table}`)
}

for (const table of guardedTables) {
  if (table === 'b_votes') continue
  query(`SELECT 1 FROM ${table}`)
}

for (const table of guardedTables) {
  query(`SELECT 1 FROM ${table}`)
}

function afterSwitch(table: (typeof guardedTables)[number]) {
  switch (table) {
    case 'a_votes':
      return
    default:
      query(`SELECT 1 FROM ${table}`)
  }
}

function inSwitchCase(table: (typeof guardedTables)[number]) {
  switch (table) {
    case 'a_votes':
      query(`SELECT 1 FROM ${table}`)
      break
    default:
      break
  }
}

const guardedRows = [{ table: 'a_votes', column: 'a_id' }, { table: 'b_votes', column: 'b_id' }] as const
for (const row of guardedRows) {
  if (row.table === 'b_votes') continue
  query(`SELECT ${row.column} FROM ${row.table}`)
}

function hoistedHelper(table: (typeof guardedTables)[number]) {
  runQuery()
  if (table === 'a_votes') return
  function runQuery() {
    query(`SELECT 1 FROM ${table}`)
  }
}

function siblingCaseHelper(table: (typeof guardedTables)[number]) {
  switch (table) {
    case 'a_votes':
      runQuery()
      break
    default:
      function runQuery() {
        query(`SELECT 1 FROM ${table}`)
      }
      break
  }
}

const baseRows = [{ table: 'a_votes', column: 'a_id' }, { table: 'b_votes', column: 'b_id' }] as const
const derivedTables = [...baseRows.map(row => row.table)]

for (const table of derivedTables) {
  if (table === 'a_votes') query(`SELECT 1 FROM ${table}`)
}

for (const table of derivedTables) {
  if (table === 'b_votes') continue
  query(`SELECT 1 FROM ${table}`)
}

function findThenGuard(voteTable: string) {
  const row = baseRows.find(r => r.table === voteTable)
  if (!row) return
  if (row.table === 'a_votes') query(`SELECT ${row.column} FROM ${row.table}`)
}

function findDestructureThenGuard(voteTable: string) {
  const row = baseRows.find(r => r.table === voteTable)
  if (!row) return
  const { table, column } = row
  if (table === 'a_votes') query(`SELECT ${column} FROM ${table}`)
}
