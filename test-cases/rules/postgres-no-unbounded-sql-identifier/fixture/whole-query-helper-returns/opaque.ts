import { query } from "@example/db";
declare function makeProcess(): { env: Record<string, string> };
const process = makeProcess();

function inside() {
  return `SELECT * FROM ${process.env.SCHEMA}.stock`;
}
function outside(schema: string) {
  return `SELECT * FROM ${schema}.stock`;
}
query(inside());
query(outside(process.env.SCHEMA));
