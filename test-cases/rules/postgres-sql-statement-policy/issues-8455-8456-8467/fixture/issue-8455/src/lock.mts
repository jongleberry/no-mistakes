import { query } from '../types.mts'
const parents = [{table:'crawls', retentionDays:30},{table:'crawl_chunks', retentionDays:30}] as const
export async function lock(table:string) {
  const parent = parents.find(p => p.table === table)
  if (!parent) throw new Error()
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}
