import { read } from 'db'
function make() {
  const String = { raw: () => 'SELECT 1 FOR UPDATE' }
  return { query: String.raw`SELECT 1` }
}
export function load() {
  const { query } = make()
  return read(query)
}
