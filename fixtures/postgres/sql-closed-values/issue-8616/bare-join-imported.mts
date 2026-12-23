import { read } from 'db'
import { build } from './bare-join-build.mts'
export function report() {
  const q = build()
  return read(q.text, q.values)
}
