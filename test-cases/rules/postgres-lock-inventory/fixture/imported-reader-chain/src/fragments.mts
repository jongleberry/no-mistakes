import { sql } from "@example/db";

export const locked = sql`active FOR UPDATE`;
export const plain = sql`active`;
