import { query as execute } from "@synthetic/store"; export function query(sql: string) { return execute(sql); }
