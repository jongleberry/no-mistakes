import { read } from '@app/db'
import sql from 'sql-template-strings'

// A helper that joins ordinary words is still a bound value in an sql tag.
function label(parts: string[]): string {
  return parts.join(' ')
}

function check(parts: string[]): string {
  return parts.join(',')
}

function csv(items: string[]): string {
  return items.join(',')
}

const marked = (items: string[]) => items.map(item => `${item} `).join(',')

export async function byConstantList() {
  return await read(sql`SELECT id FROM widgets WHERE label = ${csv(['a', 'b'])}`)
}

// Read as text, this list would lock the rows.
export async function byConstantWords() {
  return await read(sql`SELECT id FROM widgets WHERE label = ${csv(['label FOR UPDATE'])}`)
}

export async function byMappedWords() {
  return await read(sql`SELECT id FROM widgets WHERE label = ${marked(['label FOR UPDATE'])}`)
}

// The same call in an untagged template is text, so its lock is reported.
export async function constantWordsAsText() {
  return await read(`SELECT id FROM widgets WHERE label = ${csv(['label FOR UPDATE'])}`)
}

export async function byLabel(parts: string[]) {
  return await read(sql`SELECT id FROM widgets WHERE label = ${label(parts)}`)
}

export async function byListLabel() {
  return await read(sql`SELECT id FROM widgets WHERE label = ${label(['blue', 'round'])}`)
}

function build(parts: string[]) {
  check(parts)
  return sql`SELECT id FROM widgets`
}

export async function afterCheck(parts: string[]) {
  return await read(build(parts))
}
