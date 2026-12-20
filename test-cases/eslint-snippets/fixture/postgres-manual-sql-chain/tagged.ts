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

function query(statement: string) {
  run.unsafe(statement);
  let mutable = statement;
  run.unsafe(mutable);
  run.unsafe("SELECT 1");
  sql.unsafe(statement);
}
