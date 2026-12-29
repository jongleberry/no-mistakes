import { inspectParcel } from "parcel-store"
import { mint, locate, batches } from "./warehouse.mts"
import { manifest } from "./statements.mts"

export async function isolate() {
  const stamp = await mint()
  const shelf = await locate()
  await inspectParcel(manifest(stamp, 0, [], []))
  await inspectParcel(manifest(shelf.aisle, 0, [], []))
  for (const batch of batches(["x"], 1)) {
    await inspectParcel(manifest(0, 0, batch, []))
  }
}
