import { query } from "@example/db";
import { process } from "node:process";

function inside() {
  return `SELECT * FROM ${process.env.SCHEMA}.stock`;
}
function outside(schema: string) {
  return `SELECT * FROM ${schema}.stock`;
}
query(inside());
query(outside(process.env.SCHEMA));
