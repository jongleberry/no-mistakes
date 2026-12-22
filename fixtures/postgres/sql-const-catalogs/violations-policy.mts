import { query, read } from 'db'
import { names } from './issue-8541-names.mts'

export async function bannedLoop() {
  for (const table of names) {
    await query(`ALTER SYSTEM SET work_mem = '${table}'`)
  }
}

function buildBanned() {
  return { text: 'ALTER SYSTEM SET work_mem = 1', values: [] }
}

export async function bannedBuilder() {
  const q = buildBanned()
  return read(q.text, q.values)
}
