import {read} from 'db'
import {names, first, second, lookup, records} from './data.mts'
import {build} from './builder.mts'
export function sample(){
 return read(`SELECT * FROM (${names.map((n,i)=>`SELECT '${n}'::text${i===0?' AS label':''},id FROM ${n}`).join(' UNION ALL ')}) u`)
}
export function report(on:boolean){
 const q=build(on)
 return read(q.text,q.values)
}
const live=records.filter(r=>r.live)
export function page(name:string){
 const r=live.find(r=>r.table===name)
 if(!r)throw Error()
 return read(`SELECT id FROM ${r.table}`)
}
export function keyed(k:'r'|'b'){
 const {table,label}=lookup(k)
 return read(`SELECT ${label} FROM ${table}`)
}
const configs=[first,second]
export function find(name:string){
 const c=configs.find(c=>c.table===name)
 if(!c)throw Error()
 return read(`SELECT '${c.label}' FROM ${c.table}`)
}
export function pending(name?:string){
 const selected=names.filter(n=>!name||n===name)
 const exists=(n:string)=>`EXISTS (SELECT 1 FROM ${n})`
 return read(`SELECT (${selected.map(exists).join(' OR ')})`)
}
type Kind='r'|'b'
const tables={r:'red',b:'blue'} as const satisfies Record<Kind,string>
function lock(k:Kind){return `SELECT id FROM ${tables[k]} LIMIT 1 FOR UPDATE`}
export function run(k:Kind){return read(lock(k))}
