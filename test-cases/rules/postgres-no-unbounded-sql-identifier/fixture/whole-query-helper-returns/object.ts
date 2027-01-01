import { query } from "@example/db";
const process = { env: { SCHEMA: "public" } };

function inside() {
  return `SELECT * FROM ${process.env.SCHEMA}.stock`;
}
function outside(schema: string) {
  return `SELECT * FROM ${schema}.stock`;
}
query(inside());
query(outside(process.env.SCHEMA));
