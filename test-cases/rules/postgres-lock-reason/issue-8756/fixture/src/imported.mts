import { read } from '@app/db'
import sql from 'sql-template-strings'
import {
  aliased,
  chosen,
  defaultAlias,
  fixed,
  fixedArrow,
  FROM_CHECKED,
  FROM_KEYS,
  FROM_LITERAL,
  FROM_MAPPED_KEYS,
  FROM_VALUES,
  JOINED,
  literalList,
  MAPPED,
  nested,
  optionalAlias,
  TEXT,
  throughConstant,
} from './columns.mts'

export async function appendsText(id: string) {
  return await read(sql`SELECT `.append(TEXT).append(sql` FROM widgets w WHERE w.id = ${id}`))
}

export async function appendsJoined(id: string) {
  return await read(sql`SELECT `.append(JOINED).append(sql` FROM widgets w WHERE w.id = ${id}`))
}

export async function appendsInStatements(id: string) {
  const query = sql`SELECT `
  query.append(JOINED)
  query.append(sql` FROM widgets w WHERE w.id = ${id}`)
  return await read(query)
}

export async function fromJoined() {
  return await read(`SELECT ${JOINED} FROM widgets w`)
}

export async function fromMapped() {
  return await read(`SELECT ${MAPPED} FROM widgets w`)
}

export async function fromKeys() {
  return await read(`SELECT ${FROM_KEYS} FROM widgets w`)
}

export async function fromValues() {
  return await read(`SELECT ${FROM_VALUES} FROM widgets w`)
}

export async function fromChecked() {
  return await read(`SELECT ${FROM_CHECKED} FROM widgets w`)
}

export async function fromLiteral() {
  return await read(`SELECT ${FROM_LITERAL} FROM widgets w`)
}

export async function fromMappedKeys() {
  return await read(`SELECT ${FROM_MAPPED_KEYS} FROM widgets w`)
}

export async function callsFixed(id: string) {
  return await read(sql`SELECT `.append(fixed()).append(sql` FROM widgets w WHERE w.id = ${id}`))
}

export async function callsFixedArrow() {
  return await read(`SELECT ${fixedArrow()} FROM widgets w`)
}

export async function callsThroughConstant() {
  return await read(`SELECT ${throughConstant()} FROM widgets w`)
}

export async function callsAliased(id: string) {
  return await read(
    sql`SELECT `.append(aliased('w')).append(sql` FROM widgets w WHERE w.id = ${id}`),
  )
}

export async function callsDefaultAlias() {
  return await read(`SELECT ${defaultAlias()} FROM widgets w`)
}

export async function callsWithoutAlias() {
  return await read(`SELECT ${optionalAlias()} FROM widgets w`)
}

export async function callsWithAlias() {
  return await read(`SELECT ${optionalAlias('w')} FROM widgets w`)
}

export async function callsChosen() {
  return await read(`SELECT ${chosen('w')} FROM widgets w`)
}

export async function callsNested() {
  return await read(`SELECT ${nested('w')} FROM widgets w`)
}

export async function callsLiteralList() {
  return await read(`SELECT ${literalList('w')} FROM widgets w`)
}
