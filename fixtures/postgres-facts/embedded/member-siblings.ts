import { query, sql, sql as tag } from "@example/db";
import * as db from "@example/db";
query(tag.unsafe`DELETE FROM users WHERE ${tag.join(parts, tag.fragment` AND `)}`);
query(tag.unsafe`SELECT ${tag.raw(column)} FROM users`);
query(tag.unsafe`SELECT * FROM users ${tag.fragment`FOR UPDATE`}`);
query(tag.fragment`BEGIN`);
query(tag.unsafe`SELECT * FROM users WHERE id = ${id}`);
query(tag.unsafe`SELECT * FROM (${tag.type(schema)`SELECT 1`}) t`);
query(tag.unsafe`SELECT ${tag.type(schema).extend(extra)(opts)`SELECT 2`}`);
query(tag.unsafe`SELECT ${db.sql.type(schema)`SELECT 3`}`);
query(tag.type(schema)`SELECT 4`);
query(tag.unsafe`SELECT ${format(x)}`);
query(tag.unsafe`SELECT ${db.other.type(schema)`value`}`);
function shadow(tag: any) {
  query(sql.unsafe`SELECT ${tag.type(schema)`value`}`);
}
