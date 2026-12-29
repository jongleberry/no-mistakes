import sql from "sql-template-strings";
import { query } from "@example/db";

export function archive(settings, key) {
  const statement = sql`delete from `.append(settings.storage.bucket).append(sql` where key = ${key}`);
  return query(statement);
}
export function list(settings) {
  return query(sql`select * from `.append(settings.storage.bucket));
}
export function fixed(settings) {
  return query(sql`select * from ledger where key = ${settings.storage.bucket}`);
}
export function extra(settings) {
  return query(sql`select * from ledger `.append(settings.tail));
}
