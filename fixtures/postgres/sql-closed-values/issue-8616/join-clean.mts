import SQL from 'sql-template-strings'
import { read } from 'db'
const words = ['a', 'b'] as const
function labelled() {
  const query = SQL`SELECT id FROM cats`
  const note = words.map((word) => `${word}`).join('')
  return query
}
export const run = () => read(labelled())
