import { inspectParcel, dispatch } from "parcel-store"
import * as depot from "./warehouse.mts"
import { visit } from "./warehouse.mts"
import { label, manifest } from "./statements.mts"

export async function relay() {
  const stamp = await depot.mint()
  const { aisle, bin } = await depot.locate()
  const [first] = await depot.mint()
  await visit(async () => {
    await visit(async () => {
      await inspectParcel(label(stamp, new Date()))
      await inspectParcel(label(first))
      for (const part of depot.batches(["yellow"], 1)) {
        await dispatch(manifest(aisle, bin, part, []))
        await dispatch(label(aisle, new Date()))
      }
    })
  })
}

export async function packed() {
  const record = await depot.packageStamp("blue")
  await inspectParcel(label(record.pair))
}
