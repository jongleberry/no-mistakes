const names=['red','blue'] as const
export function build(on:boolean){
 const filters:string[]=[]
 if(on) filters.push('AND ok')
 const text=`WITH x AS (SELECT id FROM src WHERE active ${filters.join(' ')}) SELECT * FROM (${names.map(n=>`SELECT id FROM ${n}`).join(' UNION ALL ')}) u`
 return {text,values:[]}
}
