import { openLedger } from "parcel-store"
import { register, split } from "parcel-jobs"
import { packQuery, sql } from "./plans.mts"
import { scan } from "./scan.mts"

register(async (codes) => {
  await using ledger = await openLedger()
  await ledger(sql`SELECT 1`)
  const { rows: locations } = await scan()
  const location = locations[0]
  const rows = []
  for (const group of split(codes, 4)) {
    const batch = await ledger(packQuery(location.depot, location.rack, group, []))
    rows.push(...batch.rows)
  }
  return rows
})
