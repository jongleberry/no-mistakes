import {read} from 'db'
import {lookup,names} from '../issue-9767/data.mts'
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
const pairs=[{left:'r',right:'b'},{left:'b',right:'r'}] as const
export function columns(){
 for(const pair of pairs){
  const {left,right}=pair
  const {table:x}=lookup(left)
  const {table:y}=lookup(right)
  if(x==='red')return read(`SELECT * FROM ${y}`)
 }
}
export function copies(name?:string){
 const a=names.filter(n=>!name||n===name)
 const b=names.filter(n=>!name||n===name)
 return read(`SELECT ${a.map(n=>`${n}.id`).join(',')} FROM ${b.map(n=>`${n}`).join(',')}`)
}
export function guardedSelection(name?:string){
 if(name!=='red')return
 const selected=names.filter(n=>!name||n===name)
 return read(`SELECT * FROM ${selected.map(n=>`${n}`).join(',')}`)
}
export function guardedLength(name?:string){
 const selected=names.filter(n=>!name||n===name)
 if(selected.length!==1)return
 return read(`SELECT * FROM ${selected.map(n=>`${n}`).join(',')}`)
}
export function guardedTemplate(name?:string){
 const selected=names.filter(n=>!name||n===name)
 if(`${selected.map(n=>`${n}`).join(',')}`!=='red')return
 return read(`SELECT * FROM ${selected.map(n=>`${n}`).join(',')}`)
}
export function guardedAlias(name?:string){
 const selected=names.filter(n=>!name||n===name)
 const joined=`${selected.map(n=>`${n}`).join(',')}`
 if(joined!=='red')return
 return read(`SELECT * FROM ${selected.map(n=>`${n}`).join(',')}`)
}
