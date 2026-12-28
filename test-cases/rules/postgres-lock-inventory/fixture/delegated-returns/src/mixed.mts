import { ACTIVE_LOCKED } from "./frag.mts";

function Number() {
  return ACTIVE_LOCKED;
}

export function mixed(on) {
  if (on) return 1;
  return Number();
}

export const nested = (on) => (on ? 1 : { value: ACTIVE_LOCKED });
