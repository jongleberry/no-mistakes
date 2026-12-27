import { sql } from "@example/db";

const config = { pageSize: 10, order: sql`FOR UPDATE`, nested: { limit: 5, order: sql`FOR SHARE` } };
export const PAGE = config.pageSize;
export const LIMIT = config.nested.limit;
export const ORDER = config.nested.order;
export const NESTED = config.nested;
export const MAYBE = enabled ? config.order : config.pageSize;

const clauses = { lock: sql`FOR UPDATE`, count: 20 };
const nestedConfig = { strict: sql`FOR SHARE`, clauses };
export const THROUGH_ALIAS = nestedConfig.clauses.lock;
export const COUNT = nestedConfig.clauses.count;

const base = { order: sql`FOR UPDATE`, size: 8 };
const spreadConfig = { strict: sql`FOR SHARE`, ...base };
export const THROUGH_SPREAD = spreadConfig.order;
export const SIZE = spreadConfig.size;

const alias = nestedConfig.clauses;
export default alias.lock;
const unknown = { strict: sql`FOR SHARE`, ...loadOptions(), limit: 4 };
export const UNKNOWN = unknown.order;
export const KNOWN = unknown.limit;
