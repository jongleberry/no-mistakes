import type {TransactionQuery} from 'db'
import type {Provider} from './providers.mts'
export function lock(query:TransactionQuery,provider:Provider,id?:string){
 return query(id
   ? `SELECT id FROM ${provider}_accounts WHERE cutoff < $1 AND id=$2 ORDER BY cutoff,id LIMIT 1 FOR NO KEY UPDATE SKIP LOCKED`
   : `SELECT id FROM ${provider}_accounts WHERE cutoff < $1 ORDER BY cutoff,id LIMIT 1 FOR NO KEY UPDATE SKIP LOCKED`,id?[1,id]:[1])
}
