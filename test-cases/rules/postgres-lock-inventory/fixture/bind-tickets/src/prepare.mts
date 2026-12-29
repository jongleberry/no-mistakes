import { dispatch, type Ledger } from "parcel-store"
import { stamp, lane, uncertain } from "./numbers.mts"

export async function reserve() {
  const token = stamp(17)
  await dispatch("UPDATE parcels SET code = $1", [`ready-${token}`])
  return token
}

export async function seating(run: Ledger) {
  const room = lane(4)
  const { rows: chairs } = await run("SELECT code FROM parcels")
  const chair = chairs[0].code
  const labels = chairs.map(item => item.code).toSorted()
  return { chair, room, labels }
}

export async function mixed(run: Ledger, flag) {
  const clause = uncertain(flag)
  const { rows: chairs } = await run("SELECT code FROM parcels")
  return { chair: chairs[0].code, clause }
}
