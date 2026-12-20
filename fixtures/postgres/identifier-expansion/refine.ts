import { query } from '@example/db'

const tables = ['a_votes'] as const
function unrelated(tables: string[]) { consume(tables) }
function local() { const tables = ['other']; consume(tables) }
for (const table of tables) query(`SELECT 1 FROM ${table}`)

const escaped = [{ table: 'a_votes' }]
consume(escaped)
for (const { table: target } of escaped) query(`SELECT 1 FROM ${target}`)
function unresolved() {
  const hit = escaped.find(r => r.table === 'a_votes')
  if (!hit) return
  query(`SELECT 1 FROM ${hit.table}`)
}

const choices = [
  { key: 'k0', table: 'b_votes' },
  { key: 'k1', table: 'b_votes' },
  { key: 'k2', table: 'b_votes' },
  { key: 'k3', table: 'b_votes' },
  { key: 'k4', table: 'b_votes' },
  { key: 'k5', table: 'b_votes' },
  { key: 'k6', table: 'b_votes' },
  { key: 'k7', table: 'b_votes' },
  { key: 'k8', table: 'b_votes' },
  { key: 'k9', table: 'b_votes' },
  { key: 'k10', table: 'b_votes' },
  { key: 'k11', table: 'b_votes' },
  { key: 'k12', table: 'b_votes' },
  { key: 'k13', table: 'b_votes' },
  { key: 'k14', table: 'b_votes' },
  { key: 'k15', table: 'b_votes' },
  { key: 'k16', table: 'b_votes' },
  { key: 'k17', table: 'b_votes' },
  { key: 'k18', table: 'b_votes' },
  { key: 'k19', table: 'b_votes' },
  { key: 'k20', table: 'b_votes' },
  { key: 'k21', table: 'b_votes' },
  { key: 'k22', table: 'b_votes' },
  { key: 'k23', table: 'b_votes' },
  { key: 'k24', table: 'b_votes' },
  { key: 'k25', table: 'b_votes' },
  { key: 'k26', table: 'b_votes' },
  { key: 'k27', table: 'b_votes' },
  { key: 'k28', table: 'b_votes' },
  { key: 'k29', table: 'b_votes' },
  { key: 'k30', table: 'b_votes' },
  { key: 'k31', table: 'b_votes' },
  { key: 'k32', table: 'b_votes' },
  { key: 'k33', table: 'b_votes' },
  { key: 'k34', table: 'b_votes' },
  { key: 'k35', table: 'b_votes' },
  { key: 'k36', table: 'b_votes' },
  { key: 'k37', table: 'b_votes' },
  { key: 'k38', table: 'b_votes' },
  { key: 'k39', table: 'b_votes' },
  { key: 'k40', table: 'b_votes' },
  { key: 'k41', table: 'b_votes' },
  { key: 'k42', table: 'b_votes' },
  { key: 'k43', table: 'b_votes' },
  { key: 'k44', table: 'b_votes' },
  { key: 'k45', table: 'b_votes' },
  { key: 'k46', table: 'b_votes' },
  { key: 'k47', table: 'b_votes' },
  { key: 'k48', table: 'b_votes' },
  { key: 'k49', table: 'b_votes' },
  { key: 'k50', table: 'b_votes' },
  { key: 'k51', table: 'b_votes' },
  { key: 'k52', table: 'b_votes' },
  { key: 'k53', table: 'b_votes' },
  { key: 'k54', table: 'b_votes' },
  { key: 'k55', table: 'b_votes' },
  { key: 'k56', table: 'b_votes' },
  { key: 'k57', table: 'b_votes' },
  { key: 'k58', table: 'b_votes' },
  { key: 'k59', table: 'b_votes' },
  { key: 'k60', table: 'b_votes' },
  { key: 'k61', table: 'b_votes' },
  { key: 'k62', table: 'b_votes' },
  { key: 'k63', table: 'b_votes' },
  { key: 'wanted', table: 'a_votes' },
  { key: 'wanted', table: 'never' },
] as const
function lookup() {
  const match = choices.find(r => r.key === 'wanted')
  if (!match) { console.log('missing'); return }
  query(`SELECT 1 FROM ${match.table}`)
}
const fallback = [{ key: 'wanted', table: 'a_votes' }] as const
function fallthrough() {
  const maybe = fallback.find(r => r.key === 'wanted')
  if (!maybe) { console.log('missing') }
  query(`SELECT 1 FROM ${maybe.table}`)
}

type Names = 'a_votes' | 't1' | 't2' | 't3' | 't4' | 't5' | 't6' | 't7' | 't8' | 't9' | 't10' | 't11' | 't12' | 't13' | 't14' | 't15' | 't16'
function named(table: Names) {
  query(`SELECT 1 FROM ${table}`)
}
const modes = ['', 'filter'] as const
for (const mode of modes) {
  query(`SELECT 1 FROM a_votes ${mode === '' ? 'LIMIT 1' : 'LIMIT 2'}`)
  query(`SELECT 1 FROM ${mode}`)
}
