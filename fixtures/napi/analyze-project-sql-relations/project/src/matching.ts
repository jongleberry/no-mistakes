import { sql } from "@example/db";

export const bare = sql`SELECT 1 FROM items`;
export const inPublic = sql`SELECT 1 FROM public.items`;
export const inOther = sql`SELECT 1 FROM other.items`;
export const quoted = sql`SELECT 1 FROM "Items"`;
export const unrelated = sql`SELECT 1 FROM tags`;
export const broken = sql`SELEC 1 FROM items`;
