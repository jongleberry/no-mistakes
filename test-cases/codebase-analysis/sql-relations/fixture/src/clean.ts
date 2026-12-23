// sql: SELECT id FROM items
import { sql } from "other-package";

export const text = "SELECT id FROM items";
export const tagged = sql`SELECT id FROM items`;
