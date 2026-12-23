import { read } from 'db'
const names = ['cats', 'dogs']
names.push(more())
export async function pushed(position: number) {
  const table = names[position]
  if (!table) return
  return read(`SELECT * FROM ${table}`)
}
