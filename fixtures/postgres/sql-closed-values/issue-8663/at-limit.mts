import { read } from 'db'
type Shard = 's1' | 's2' | 's3' | 's4' | 's5' | 's6' | 's7' | 's8' | 's9' | 's10' | 's11' | 's12' | 's13' | 's14' | 's15' | 's16'
function selectSql(shard: Shard) {
  return `SELECT id FROM cats_${shard}`
}
export function list(shard: Shard) {
  return read(selectSql(shard))
}
