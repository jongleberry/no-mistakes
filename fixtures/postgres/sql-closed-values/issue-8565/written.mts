import { read } from 'db'
const pages = [{ table: 'cats' }]
pages[0].table = more()
export async function written(position: number) {
  const page = pages[position]
  if (!page) return
  return read(`SELECT * FROM ${page.table}`)
}
