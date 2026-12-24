import { read } from '@app/db'
import sql from 'sql-template-strings'

const ALL = ['w.*', 'p.name'] as const
const LOCKED = { from: 'FROM widgets w', lock: 'FOR UPDATE' }

function everything(): string {
  return ALL.join(', ')
}

function prefixed(alias: string): string {
  return ['*', 'name'].map(name => `${alias}.${name}`).join(', ')
}

export async function starFromList() {
  return await read(sql`SELECT `.append(everything()).append(sql` FROM widgets w, parts p`))
}

export async function starFromAlias() {
  return await read(`SELECT ${prefixed('w')} FROM widgets w`)
}

export async function lockFromValues() {
  return await read(`SELECT id ${Object.values(LOCKED).join(' ')}`)
}

// JavaScript lists '1' before '2', so the lock comes last.
export async function integerKeys() {
  return await read(`SELECT id ${Object.values({ '2': 'FOR UPDATE', '1': 'FROM widgets w' }).join(' ')}`)
}
