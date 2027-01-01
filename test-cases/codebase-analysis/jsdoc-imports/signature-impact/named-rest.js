/** @import { Credit as CreditAlias } from "./ledger.js" */
/** @param {...CreditAlias} entries */
export function sumAliasRest(...entries) {
  return entries.length;
}
