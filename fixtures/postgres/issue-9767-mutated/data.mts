export const first = {table:'red',label:'r'}
const catalog = {r:first} as const
export function lookup(k:'r'){return catalog[k]}
