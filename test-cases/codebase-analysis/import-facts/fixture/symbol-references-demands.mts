import * as ns from "./ns.mts";
import type { Shape } from "./types.mts";
import { alpha, helper } from "./values.mts";

export function run(item: Shape): number {
  helper();
  const value = alpha;
  return ns.price(item) + value;
}
