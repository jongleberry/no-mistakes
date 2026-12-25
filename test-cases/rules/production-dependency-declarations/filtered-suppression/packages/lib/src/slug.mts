// no-mistakes-disable-next-line production-dependency-declarations: bundled at build time
import leftPad from "left-pad";

export function slug() {
  return leftPad("x", 5);
}
