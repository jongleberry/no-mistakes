import { tables, page } from './provider'

const row: { table: string } = tables[0]
row.table = 'c_votes'
page(tables[0].table)
