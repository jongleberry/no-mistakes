import { read } from 'db'
const pages = [{ table: 'cats' }]
export async function rowWritten(position: number) {
  const page = pages[position]
  if (!page) return
  page.table = more()
  return read(`SELECT * FROM ${page.table}`)
}
