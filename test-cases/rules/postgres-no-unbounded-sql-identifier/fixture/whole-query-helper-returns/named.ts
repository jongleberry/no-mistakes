import { query } from "@example/db";
import { env } from "node:process";

function inside() {
  return `SELECT * FROM ${env.SCHEMA}.stock`;
}
function outside(schema: string) {
  return `SELECT * FROM ${schema}.stock`;
}
query(inside());
query(outside(env.SCHEMA));
