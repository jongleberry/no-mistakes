import { execute } from "@example/db";
import sql from "sql-template-strings";

const statement = sql`/* read-orders */ SELECT (`;
if (enabled) statement.append("1)");
// no-mistakes-disable-next-line postgres-require-query-annotation: Consumer verifies composed SQL.
execute(statement);
