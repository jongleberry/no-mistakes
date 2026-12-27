import { query as execute } from "pg";
export function query() { return execute("SELECT 1"); }
