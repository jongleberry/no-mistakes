import { query } from "@example/db";
import { imported } from "./build";

export function parameter(sql: string) {
  return query(sql);
}
export function parameterObject(sql: string) {
  return query({ text: sql });
}
export function importedText() {
  return query(imported);
}
