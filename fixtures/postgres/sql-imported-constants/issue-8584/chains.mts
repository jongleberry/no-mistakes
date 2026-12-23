import { read } from 'db'
import { buildReplacedJoin, buildSplitJoin, buildUpperJoin } from './chain-build.mts'
export function splitJoinUnproven() {
  const q = buildSplitJoin()
  return read(q.text, q.values)
}
export function upperJoinUnproven() {
  const q = buildUpperJoin()
  return read(q.text, q.values)
}
export function replacedJoinUnproven() {
  const q = buildReplacedJoin()
  return read(q.text, q.values)
}
