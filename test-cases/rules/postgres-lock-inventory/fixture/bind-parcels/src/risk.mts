import { dispatch } from "parcel-store"
import { bundle, altered } from "./controls.mts"
import { label } from "./statements.mts"

export async function checkSeals() {
  const sealed = await bundle()
  const changed = await altered()
  await dispatch(label(sealed.seal)) // GAP
  await dispatch(label(changed.seal)) // GAP
}

export async function shadow(Date) {
  await dispatch(label("postmark", new Date())) // GAP
}
