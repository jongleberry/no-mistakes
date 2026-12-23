import { read } from 'db'
function build(subjects: string[]) {
  return { text: subjects.map((s) => `SELECT id FROM ${s}`).join(' UNION ALL '), values: [] }
}
export function report(subjects: string[]) {
  const q = build(subjects)
  return read(q.text, q.values)
}
