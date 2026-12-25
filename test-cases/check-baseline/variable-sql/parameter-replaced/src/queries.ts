import { query } from "@example/db";

export function parameter(id: string) {
  const sql = "DELETE FROM users WHERE " + id;
  return query(sql);
}
export function parameterObject(id: string) {
  const sql = "DELETE FROM users WHERE " + id;
  return query({ text: sql });
}
export function importedText(id: string) {
  const imported = "DELETE FROM users WHERE " + id;
  return query(imported);
}
