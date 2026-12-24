import { read } from '@app/db'
import sql from 'sql-template-strings'
import { afterCsv, afterWords, filteredAfterCsv, words } from './joiners.mts'

function localWords({ parts }: { parts: string[] }): string {
  return parts.join(' ')
}

// A joined option is a bound value in an sql tag, like a joined list.
export async function byLocalWords(parts: string[]) {
  return await read(sql`SELECT id FROM widgets WHERE label = ${localWords({ parts })}`)
}

export async function byLocalConstantWords() {
  return await read(
    sql`SELECT id FROM widgets WHERE label = ${localWords({ parts: ['label FOR UPDATE'] })}`,
  )
}

export async function byImportedWords(parts: string[]) {
  return await read(sql`SELECT id FROM widgets WHERE label = ${words({ parts })}`)
}

export async function byImportedConstantWords() {
  return await read(
    sql`SELECT id FROM widgets WHERE label = ${words({ parts: ['label FOR UPDATE'] })}`,
  )
}

function buildAfterWords(parts: string[]) {
  localWords({ parts })
  return sql`SELECT id FROM widgets FOR UPDATE`
}

// An object can hold a statement, so a dropped call given one keeps these unread.
export async function afterLocalWords(parts: string[]) {
  return await read(buildAfterWords(parts))
}

export async function afterImportedWords(parts: string[]) {
  return await read(afterWords(parts))
}

export async function afterImportedCsv(parts: string[]) {
  return await read(afterCsv(parts))
}

export async function filteredAfterImportedCsv(parts: string[]) {
  return await read(filteredAfterCsv(sql`label = 'blue'`, parts))
}
