import { query } from "@example/db";

export const lockOrder = (id: string) =>
  query("SELECT id FROM orders WHERE id = $1 FOR UPDATE", [id]);
