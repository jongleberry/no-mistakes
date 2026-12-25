import {write} from '@data-stores/psql'
import {catalog} from './catalog.mts'
export function remove(kind:keyof typeof catalog){
 const target=catalog[kind]
 return write(`UPDATE ${target.table} SET removed_at=NOW() WHERE ${target.column}=$1`,[1])
}
