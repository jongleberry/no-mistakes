/** @import * as ns from "./ledger.js" */
/** @param {...ns.Credit=} entries */
/** @type {function(...ns.Credit): void} */
export function handleRestFn(...entries) {
  return entries.length;
}
