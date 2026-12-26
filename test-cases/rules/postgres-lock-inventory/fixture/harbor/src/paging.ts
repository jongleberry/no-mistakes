import sql from "sql-template-strings"
import { query } from "@harbor/db"

const columns = Object.keys({ id: true, name: true })
function projection(alias: string) {
  return columns.map(column => `${alias}.${column}`).join(', ')
}

export async function list(after?: string) {
  return query(
    sql`SELECT `.append(projection('i')).append(sql` FROM berths i`)
      .append(after ? sql` WHERE i.id < ${after}` : sql``)
      .append(sql` ORDER BY i.id DESC LIMIT 10`)
  )
}

export function reserve(exclusive: boolean) {
  return query(sql`SELECT `.append(projection("b")).append(sql` FROM berths b`)
    .append(exclusive ? sql` FOR UPDATE` : sql` FOR SHARE`))
}
