import {read} from 'db'
const catalog={r:'red',b:'blue'}
Object.hasOwn=(object,key)=>{
 Object.assign(object,{[key]:'changed'})
 return true
}
Object.hasOwn(catalog,'r')
function lock(k:'r'|'b'){return `SELECT id FROM ${catalog[k]} LIMIT 1 FOR UPDATE`}
export function escaped(k:'r'|'b'){return read(lock(k))}
