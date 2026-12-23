import { read } from 'db'
const subjects = ['cat', 'dog'] as const
function build() {
  return { text: subjects.map((s) => `SELECT id FROM ${s}`).join(' UNION ALL '), values: [] }
}
export function report() {
  const q = build()
  return read(q.text, q.values)
}
