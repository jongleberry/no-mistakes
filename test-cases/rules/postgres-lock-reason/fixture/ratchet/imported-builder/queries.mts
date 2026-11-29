import { query } from "@example/db";
import sql from "sql-template-strings";
import { finish } from "./finish.mts";

const statement = sql`SELECT pg_advisory_lock(1), pg_advisory_lock(2)`;
void query(finish(statement));
void query(finish(statement));
void query(finish(statement));
