import { openLedger } from "parcel-store"
import { mixed } from "./prepare.mts"
import { arrange } from "./queries.mts"

export async function controls(flag) {
  await using run = await openLedger()
  const selection = await mixed(run, flag)
  await run(arrange(selection.chair, 0, [], []))
  await run(arrange(selection.clause, 0, [], []))
}
