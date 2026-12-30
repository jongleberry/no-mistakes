import { query } from "@example/db";
declare const process: { env: Record<string, string> };

function inside() {
  return `SELECT * FROM ${process.env.SCHEMA}.stock`;
}
function outside(schema: string) {
  return `SELECT * FROM ${schema}.stock`;
}
query(inside());
query(outside(process.env.SCHEMA));
