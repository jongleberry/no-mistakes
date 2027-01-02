import { read } from '@data-stores/psql'
import { build } from './query.mts'
export function run(opts: {id?: string, other?: string}) {
  const q = build(opts)
  return read(q.text, q.values)
}
