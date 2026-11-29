import sql from "sql-template-strings";
import { query } from "@example/db";
import { helperSql } from "./lock-clause.mts";

const statement = sql`/* Reserve both candidates. */`;
statement.append(helperSql);
void query(statement);
