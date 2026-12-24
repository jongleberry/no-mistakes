import { query } from "@example/db";

declare const dynamicSql: string;
await query(dynamicSql);
