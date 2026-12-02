import { execute } from "@example/db";
import sql from "sql-template-strings";

const statement = sql`/* read-orders */ SELECT (`;
if (enabled) statement.append("1)");
execute(statement);
