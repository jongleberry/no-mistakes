import { sql } from "parcel-store"

const low = 3
const high = 7

export function windowQuery(key: string, clock: Date = new Date()) {
  return sql`SELECT ${key}, ${clock}, ${low}, ${clock}, ${high}, ${clock}`
}

export function packQuery(depot, rack, group, excluded) {
  return sql`SELECT ${depot}, ${rack}, ${group}, ${excluded}`
}
export { sql }
