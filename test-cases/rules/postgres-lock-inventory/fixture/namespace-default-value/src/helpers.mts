import { sql } from "@example/db";
import PAGE from "./config.mts";
export function page() { return sql`SELECT id FROM members LIMIT ${PAGE}`; }
