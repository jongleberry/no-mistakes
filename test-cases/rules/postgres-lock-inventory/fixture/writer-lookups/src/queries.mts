import sql from 'sql-template-strings'

export function listing(region, code) {
  return sql`SELECT code FROM items WHERE region = ${region.zone} AND code = ${code}`
}
export function details(code) {
  return sql`SELECT label FROM labels WHERE code = ${code}`
}
export function reserve(code) {
  return sql`SELECT code FROM stock WHERE code = ${code} FOR UPDATE`
}
