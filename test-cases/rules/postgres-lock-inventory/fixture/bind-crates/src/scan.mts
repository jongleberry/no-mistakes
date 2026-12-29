import { inspectParcel, sql } from "parcel-store"

export async function scan() {
  return inspectParcel(sql`SELECT parcel_id, code AS depot, code AS rack FROM parcels`)
}
