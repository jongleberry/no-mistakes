import { read } from 'db'
import { names } from './names.mts'
export function sample(){return read(`SELECT * FROM (${names.map(t=>`SELECT '${t}'::text AS parent_table, id FROM ONLY ${t}__default`).join(' UNION ALL ')}) u`,[])}
