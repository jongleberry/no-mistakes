/** @import * as ns from "./ledger.js" */
/** @param {...ns.Credit} entries */
export function sumRest(...entries) {
  return entries.length;
}
