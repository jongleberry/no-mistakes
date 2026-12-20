import { sql as run } from "@example/db";
import { sql } from "@example/other";

run`BEGIN`;
run.unsafe("ROLLBACK");
run("COMMIT");
run.fragment("BEGIN");
sql`BEGIN`;
function shadow(run) {
  run.unsafe("BEGIN");
}
