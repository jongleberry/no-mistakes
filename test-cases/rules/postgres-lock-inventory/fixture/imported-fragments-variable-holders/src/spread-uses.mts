import { query } from "@example/db";
import {
  activeSpread,
  calledSpread,
  namedSpread,
  packagedSpread,
  plainMember,
} from "./spread-helpers.mts";

// An empty spread cannot overwrite the fragment written before it. Indirect
// and packaged members stay unresolved rather than silent; the plain member
// beside them stays read.
export async function spreadFilters() {
  await query(activeSpread({})); // LOCK
  await query(namedSpread({})); // LOCK
  await query(calledSpread({})); // GAP
  await query(packagedSpread({})); // GAP
  await query(plainMember()); // CLEAN
}
