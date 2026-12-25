const subjects=['cat','dog'] as const
export function build(id?:string){
 const text=`SELECT * FROM (${subjects.map(s=>`SELECT id FROM ${s}`).join(' UNION ALL ')}) q`
 return {text,values:[]}
}
