import { sql as run, SQL } from "@example/driver";
import { sql } from "@example/other";

run`SELECT 1 OFFSET 1`;
run.unsafe("SELECT 2 OFFSET 1");
Runtime.sql`SELECT 3 OFFSET 1`;
const db = new SQL(url);
db`SELECT 4 OFFSET 1`;
db.begin(async (tx) => {
  await tx`SELECT 5 OFFSET 1`;
  await tx.unsafe("SELECT 6 OFFSET 1");
});
run("SELECT 7 OFFSET 1");
sql`SELECT 8 OFFSET 1`;
function shadow(Runtime, run) {
  Runtime.sql`SELECT 9 OFFSET 1`;
  run.unsafe("SELECT 10 OFFSET 1");
}
run`/* lookup */ SELECT ${id}`;
