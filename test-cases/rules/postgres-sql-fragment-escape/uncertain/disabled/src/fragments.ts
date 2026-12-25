import { sql } from "@example/sql";

export const ACTIVE = sql`deleted_at IS NULL`;
