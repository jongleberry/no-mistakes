const subjects = ['cat', 'dog'] as const
export function build() {
  return { text: subjects.map((s) => `SELECT id FROM ${s}`).join(' UNION ALL '), values: [] }
}
