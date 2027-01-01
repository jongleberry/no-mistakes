import { Paint } from "./target";

export function shadowedByLocalClass() {
  class Paint {
    constructor(public color: string) {}
  }
  return new Paint("shadowed");
}
