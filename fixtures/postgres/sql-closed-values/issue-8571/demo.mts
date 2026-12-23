import {beginTransaction} from '@data-stores/psql'
type Prefix = 'cats'|'dogs'
export function selectBatch(prefix:Prefix) {
 return `SELECT id FROM ${prefix}_batches WHERE id = $1 FOR UPDATE SKIP LOCKED`
}
export async function clean(family:string) {
 await using query = await beginTransaction()
 const prefix = family === 'admin' ? 'cats' : 'dogs'
 await query(selectBatch(prefix),[1])
}
