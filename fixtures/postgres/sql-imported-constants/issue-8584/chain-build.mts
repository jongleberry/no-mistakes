const subjects = ['cat', 'dog'] as const
const ids = ['1', '2'] as const
export function buildSplitJoin() {
  const text = `SELECT * FROM cats WHERE id IN (${ids.map((id) => `${id}`).join(', ').split(', ').join(' ')})`
  return { text, values: [] }
}
export function buildUpperJoin() {
  const text = `SELECT * FROM (${subjects.map((subject) => `SELECT id FROM ${subject}`).join(', ').toUpperCase()}) q`
  return { text, values: [] }
}
export function buildReplacedJoin() {
  const text = `SELECT * FROM (${subjects.map((subject) => `SELECT id FROM ${subject}`).join(', ').replace(',', ';')}) q`
  return { text, values: [] }
}
