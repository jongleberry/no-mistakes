import { sql } from "@example/db";

const config = { pageSize: 10, order: sql`FOR UPDATE`, nested: { limit: 5, order: sql`FOR SHARE` } };
export const PAGE = config.pageSize;
export const LIMIT = config.nested.limit;
export const ORDER = config.nested.order;
export const NESTED = config.nested;
export const MAYBE = enabled ? config.order : config.pageSize;
