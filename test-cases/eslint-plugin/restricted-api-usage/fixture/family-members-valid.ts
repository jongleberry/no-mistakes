import { parse } from "@pgsql/parser";
import * as deparser from "@pgsql/deparser";
import { deparse } from "@libpg/deparser";
export { quote } from "@pgsql/quote";
export function run() {
  deparser.quote();
  const { parseSync } = require("@libpg/parser");
  return [parse, deparse, parseSync];
}
