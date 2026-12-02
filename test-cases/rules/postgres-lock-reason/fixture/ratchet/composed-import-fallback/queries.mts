import { query } from "@example/db";
import sql from "sql-template-strings";
import { composed } from "./body.mts";

const statement = sql`/* Composed lock statements. */`;
statement.append(composed);
void query(statement);
void query(statement);
