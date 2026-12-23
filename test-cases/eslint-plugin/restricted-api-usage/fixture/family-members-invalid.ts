import { deparse } from "@pgsql/deparser";
import * as deparser from "@pgsql/deparser/sync";
import legacy = require("@pgsql/legacy");
export { deparseSync } from "@pgsql/deparser";
export * as all from "@pgsql/deparser";
export function run(key: "deparse", helper: (value: unknown) => void) {
  deparser.deparse();
  const { deparseSync } = require("@pgsql/deparser");
  deparser[key]();
  legacy.deparse();
  helper(deparser);
  return deparseSync;
}
export type Deparse = typeof deparser.deparse;
