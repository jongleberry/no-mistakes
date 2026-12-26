import sql from "sql-template-strings"
import { query } from "@harbor/db"
import { inspect, supplied, extend } from "@harbor/external"

function exposed() {
  const predicate = sql`TRUE`
  inspect(predicate)
  return predicate
}

const fields = { id: true }
extend(fields)
const changed = Object.keys(fields)
const external = Object.keys(supplied)
function altered(alias: string) {
  return changed.map(key => `${alias}.${key}`).join(", ")
}
function imported(alias: string) {
  return external.map(key => `${alias}.${key}`).join(", ")
}

export function audit(after?: string) {
  query(sql`SELECT id FROM berths WHERE `.append(exposed()))
  query(sql`SELECT `.append(altered("b")).append(sql` FROM berths b`)
    .append(after ? sql` WHERE b.id < ${after}` : sql``))
  query(sql`SELECT `.append(imported("b")).append(sql` FROM berths b`)
    .append(after ? sql` WHERE b.id < ${after}` : sql``))
}

const shared = sql`TRUE`
function revise() {
  shared.append(sql` FOR UPDATE`)
}
function indirect() {
  revise()
  return shared
}
export function inspectShared() {
  query(sql`SELECT id FROM berths WHERE `.append(indirect()))
}
