import {read} from 'db'
import {lookup} from '../issue-9767/data.mts'
export function guarded(k:'r'|'b'){
 const {table,label}=lookup(k)
 if(k==='r')return read(`SELECT ${label} FROM ${table} FOR UPDATE`)
 if(table==='blue')return read(`SELECT ${label} FROM ${table}`)
}
