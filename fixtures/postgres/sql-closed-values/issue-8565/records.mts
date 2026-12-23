import type { TransactionQuery } from '@data-stores/psql'
const pages = [{table:'cats',key:'cat_id'},{table:'dogs',key:'dog_id'}] as const
export async function lookup(query:TransactionQuery, position:number) {
 const page = pages[position]
 if (!page) return
 return query(`SELECT ${page.key} FROM ${page.table} WHERE id = $1`,[1])
}
