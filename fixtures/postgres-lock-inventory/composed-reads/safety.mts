import { read } from "@example/db";
import sql from "sql-template-strings";
import { reservation } from "./filters.mts";

export function reserve(key: string) {
  return read(reservation(key));
}

export function dynamic(fragment: string) {
  return read(sql`SELECT * FROM bins`.append(fragment));
}

function incomplete(flag: boolean, tail: string) {
  const q = sql`SELECT * FROM bins`.append(flag ? sql` ORDER BY code` : tail);
  return { q };
}

export function uncertain(flag: boolean, tail: string) {
  const { q } = incomplete(flag, tail);
  return read(q);
}
