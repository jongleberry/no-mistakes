import {read} from '@data-stores/psql'
import {CAT,DOG} from './probe-config.mts'
const targets = [CAT,DOG] as const
export async function lookup(name:string) {
 const target = targets.find(value => value.table === name)
 if (!target) throw Error()
 return read(`SELECT '${target.type}' AS kind FROM ${target.table} WHERE id = $1`,[1])
}
