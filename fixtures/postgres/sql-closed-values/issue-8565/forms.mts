import { read } from 'db'
import { imported } from './form-lists.mts'
const names = ['cats', 'dogs'] as const
const pages = [{ table: 'cats' }, { table: 'dogs' }] as const
export async function throws(position: number) {
  const table = names[position]
  if (!table) throw new RangeError()
  return read(`SELECT * FROM ${table}`)
}
export async function block(position: number) {
  const table = names[position]
  if (table) {
    return read(`SELECT * FROM ${table}`)
  }
}
export async function destructured(position: number) {
  const page = pages[position]
  if (!page) return
  const { table } = page
  return read(`SELECT * FROM ${table}`)
}
export async function importedRows(position: number) {
  const page = imported[position]
  if (!page) return
  return read(`SELECT * FROM ${page.table}`)
}
export async function afterBlock(position: number) {
  const table = names[position]
  if (table) log()
  return read(`SELECT * FROM ${table}`)
}
export async function otherBranch(position: number) {
  const table = names[position]
  if (table) log()
  else return read(`SELECT * FROM ${table}`)
}
export async function stringKey(position: string) {
  const table = names[position]
  if (!table) return
  return read(`SELECT * FROM ${table}`)
}
export async function reassigned(position: number) {
  position = next()
  const table = names[position]
  if (!table) return
  return read(`SELECT * FROM ${table}`)
}
export async function shadowed(position: number) {
  return each((position: string) => {
    const table = names[position]
    if (table) return read(`SELECT * FROM ${table}`)
  })
}
