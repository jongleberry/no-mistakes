import { ACTIVE_LOCKED } from "./spread-fragments.mts";

export function replace(options: { filter: unknown }) {
  options.filter = ACTIVE_LOCKED;
}
