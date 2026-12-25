import { held as fromList } from "./holder-list";
import { held as fromConst } from "./holder-const";
import { held as fromBarrelList } from "./barrel-list";
import { held as fromBarrelConst } from "./barrel-const";
import { q as fromPlainList } from "./plain-list";

const heldAgain = fromConst;

export function run() {
  fromList.add("viaList", {});
  fromConst.add("viaConst", {});
  fromBarrelList.add("viaBarrelList", {});
  fromBarrelConst.add("viaBarrelConst", {});
  heldAgain.add("viaHeldAgain", {});
  fromPlainList.add("viaPlainList", {});
}
