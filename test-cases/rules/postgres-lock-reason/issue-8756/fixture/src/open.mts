import { read } from '@app/db'
import sql from 'sql-template-strings'
import {
  aliased,
  argumentsList,
  blockBody,
  callsInCallback,
  extended,
  extendedList,
  FILTERED,
  FORMATTED,
  FROM_CHANGED,
  FROM_HANDED_ON,
  FROM_NUMBER_KEYS,
  FROM_NUMBERS,
  FROM_UNKNOWN_VALUE,
  fromExported,
  givenNames,
  keptList,
  namedCallback,
  pushed,
  shadowed,
  unknownSeparator,
  withIndex,
} from './open-columns.mts'

export async function filtered() {
  return await read(`SELECT ${FILTERED} FROM widgets w`)
}

export async function formatted() {
  return await read(`SELECT ${FORMATTED} FROM widgets w`)
}

export async function appendsFormatted() {
  return await read(sql`SELECT `.append(FORMATTED).append(sql` FROM widgets w`))
}

export async function changedObject() {
  return await read(`SELECT ${FROM_CHANGED} FROM widgets w`)
}

export async function handedOnObject() {
  return await read(`SELECT ${FROM_HANDED_ON} FROM widgets w`)
}

export async function unknownValue() {
  return await read(`SELECT ${FROM_UNKNOWN_VALUE} FROM widgets w`)
}

export async function numberValues() {
  return await read(`SELECT ${FROM_NUMBERS} FROM widgets w`)
}

export async function numberKeys() {
  return await read(`SELECT ${FROM_NUMBER_KEYS} FROM widgets w`)
}

export async function extendedByHelper() {
  return await read(`SELECT ${extended()} FROM widgets w`)
}

export async function extendedElsewhere() {
  return await read(`SELECT ${extendedList('w')} FROM widgets w`)
}

export async function keptByHelper() {
  return await read(`SELECT ${keptList('w')} FROM widgets w`)
}

export async function changedThroughArguments() {
  return await read(`SELECT ${argumentsList('w')} FROM widgets w`)
}

export async function pushedList() {
  return await read(`SELECT ${pushed('w')} FROM widgets w`)
}

export async function exportedList() {
  return await read(`SELECT ${fromExported('w')} FROM widgets w`)
}

export async function callInCallback() {
  return await read(`SELECT ${callsInCallback('w')} FROM widgets w`)
}

export async function indexInCallback() {
  return await read(`SELECT ${withIndex('w')} FROM widgets w`)
}

export async function blockInCallback() {
  return await read(`SELECT ${blockBody('w')} FROM widgets w`)
}

export async function functionAsCallback() {
  return await read(`SELECT ${namedCallback()} FROM widgets w`)
}

export async function namesFromCaller(names: string[]) {
  return await read(`SELECT ${givenNames(names, 'w')} FROM widgets w`)
}

export async function shadowedList() {
  return await read(`SELECT ${shadowed('id')} FROM widgets w`)
}

export async function separatorFromCaller(separator: string) {
  return await read(`SELECT ${unknownSeparator(separator)} FROM widgets w`)
}

export async function aliasFromCaller(alias: string) {
  return await read(`SELECT ${aliased(alias)} FROM widgets w`)
}
