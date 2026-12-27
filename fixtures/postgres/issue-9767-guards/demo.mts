import {read} from 'db'
import {lookup} from '../issue-9767/data.mts'
export function guarded(k:'r'|'b'){
 const {table,label}=lookup(k)
 if(k==='r')return read(`SELECT ${label} FROM ${table} FOR UPDATE`)
 if(table==='blue')return read(`SELECT ${label} FROM ${table}`)
}
import {reverse} from './reverse.mts'
export function paired(k:'r'|'b'){
 const {table:a}=lookup(k)
 const {table:b}=reverse(k)
 if(a==='red')return read(`SELECT * FROM ${b}`)
}
export function shadowed(pos:number){
 const Object={keys:(_value:object)=>['blue']}
 const jobs=[...Object.keys({red:true})]
 const target=jobs.map(table=>({table}))[pos]
 if(!target)throw Error()
 return read(`SELECT * FROM ${target.table}`)
}
