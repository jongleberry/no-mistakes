import { read } from '@app/db'
import sql from 'sql-template-strings'

// A helper that joins ordinary words is still a bound value in an sql tag.
function label(parts: string[]): string {
  return parts.join(' ')
}

function check(parts: string[]): string {
  return parts.join(',')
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
