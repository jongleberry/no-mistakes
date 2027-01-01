import { read } from 'db'
import { dynamic, aliased, optional, replaced, shadowed, escaped, conditional } from './query.mts'
import { missing } from './missing.mts'

export function run(input: any) {
  const a = dynamic(input)
  read(a.text, a.values)
  const b = aliased(input)
  read(b.text, b.values)
  const c = optional(input)
  read(c.text, c.values)
  const d = replaced(input)
  read(d.text, d.values)
  const e = shadowed(input)
  read(e.text, e.values)
  const f = escaped(input)
  read(f.text, f.values)
  const g = missing(input)
  read(g.text, g.values)
  const h = conditional(input)
  read(h.text, h.values)
}
