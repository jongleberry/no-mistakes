import assert from "node:assert/strict"
import { inspectParcel } from "parcel-store"
import { visit } from "ticket-events"
import { reserve } from "./prepare.mts"
import { schedule } from "./queries.mts"

export async function calendar() {
  const token = await reserve()
  await visit(async () => {
    const { rows } = await inspectParcel(schedule(token))
    assert.equal(rows[0].code, token)
  })
}
