import { sql } from "@example/db";
import * as db from "@example/db";
import type { Row } from "./types";
import required = require("@example/db");

const { sql: required_sql } = require("@example/db");
const whole = require("@example/db");
const picked = db.sql;
const { sql: spread } = db;

export const typed = sql<Row>`SELECT 1 FROM type_arguments`;
export const cast = (sql as any)`SELECT 1 FROM cast_tag`;
export const asserted = sql!`SELECT 1 FROM non_null_tag`;
export const computed = db["sql"]`SELECT 1 FROM computed_member`;
export const chosen = (a: boolean) => (a ? sql : picked)`SELECT 1 FROM conditional_tag`;
export const sequence = (0, sql)`SELECT 1 FROM sequence_tag`;
export const fromRequire = required_sql`SELECT 1 FROM required_binding`;
export const fromModule = whole.sql`SELECT 1 FROM required_member`;
export const fromImportEquals = required.sql`SELECT 1 FROM import_equals`;
export const viaMember = picked`SELECT 1 FROM member_alias`;
export const viaPattern = spread`SELECT 1 FROM destructured_namespace`;
export const nested = sql`SELECT * FROM items WHERE id IN (${sql`SELECT id FROM inner_template`})`;
