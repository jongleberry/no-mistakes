import { query } from "@example/db";
import { tables } from "./tables";
import "./mutate";

export function list(id: number) {
  const text = `SELECT id FROM ${tables.orders} WHERE id = $1`;
  return query(text, [id]);
}
