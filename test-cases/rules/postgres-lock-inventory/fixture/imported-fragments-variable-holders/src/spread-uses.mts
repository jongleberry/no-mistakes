import { query } from "@example/db";
import {
  activeSpread,
  calledSpread,
  namedSpread,
  packagedSpread,
  plainMember,
} from "./spread-helpers.mts";

// A namespace member that is, may be, or is not known as a fragment cannot be
// bound in silence inside the helper. The plain member beside them stays read.
export async function spreadFilters() {
  await query(activeSpread({})); // GAP
  await query(namedSpread({})); // GAP
  await query(calledSpread({})); // GAP
  await query(packagedSpread({})); // GAP
  await query(plainMember()); // CLEAN
}
