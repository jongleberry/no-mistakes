export const names = ['red','blue'] as const
export const first: Entry = {table:'red',label:'r'}
export const second: Entry = {table:'blue',label:'b'}
type Entry = {table:string,label:string}
const catalog = {r:first,b:second} as const
export function lookup(k:'r'|'b'){return catalog[k]}
const tree = {red:{one:true},blue:{two:true}} as const
export const records = Object.keys(tree).flatMap(key=>{const row=tree[key as keyof typeof tree];return Object.keys(row).map(part=>({table:[key,part].join("_"),live:true}))})
