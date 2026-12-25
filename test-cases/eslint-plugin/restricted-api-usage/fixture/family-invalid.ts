import "acorn-walk";
import { parse } from "acorn-loose";
import { d } from "@pgsql/deparser";
import a from "acorn";
import type { Node } from "@pgsql/types";
export * from "acorn-jsx";
export { full } from "acorn-walk";
export async function load() {
  await import("acorn-walk");
  require("@pgsql/parser");
}
