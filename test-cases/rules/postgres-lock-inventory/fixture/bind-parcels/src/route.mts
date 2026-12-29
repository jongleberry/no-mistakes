import { inspectParcel, dispatch } from "parcel-store"
import { mint, locate, batches, visit } from "./warehouse.mts"
import { label, manifest, allCodes } from "./statements.mts"

export async function print() {
  const stamp = await mint()
  await visit(async () => {
    await inspectParcel(label(stamp))
  })
}

export async function ship(width) {
  const shelf = await locate()
  const { rows } = await inspectParcel(allCodes())
  const codes = [...rows.map(row => row.code), `spare-${width}`]
  await visit(async () => {
    for (const batch of batches(codes, width)) {
      await dispatch(manifest(shelf.aisle, shelf.bin, batch, []))
    }
  })
}
