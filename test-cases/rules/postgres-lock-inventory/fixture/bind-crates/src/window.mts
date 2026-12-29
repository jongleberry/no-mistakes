import assert from "node:assert/strict"
import { inspectParcel } from "parcel-store"
import { register } from "parcel-jobs"
import { scan } from "./scan.mts"
import { windowQuery } from "./plans.mts"

register(async () => {
  const { rows: candidates } = await scan()
  const key = candidates[0].parcel_id
  assert(key)
  const { rows } = await inspectParcel(windowQuery(key))
  return rows
})
