import { query } from "@example/db";
function run(process: { env: { SCHEMA: string } }) {
  const e = process.env; // Not the global process, but still an open string parameter: line 4 is reported.
  query(`SELECT id FROM ${e.SCHEMA}.users`);
}
run({ env: { SCHEMA: "app" } });
