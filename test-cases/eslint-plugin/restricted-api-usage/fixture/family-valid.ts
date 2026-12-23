import "acornish";
import { parse } from "@babel/parser";
import { d } from "@pgsql-tools/deparser";
import a from "./acorn";
export * from "cuddly-acorn";
export async function load() {
  await import("acorn/dist/walk");
  require("pgsql");
}
