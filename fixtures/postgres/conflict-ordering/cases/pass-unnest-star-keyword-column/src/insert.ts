import sql from "sql-template-strings";
import { query } from "@example/db";

export function stageKeywordUnquoted(ids: string[]) {
  return query(sql`/* stageKeywordUnquoted */
    INSERT INTO items (id)
    SELECT * FROM unnest(${ids}::uuid[]) AS s("user")
    ORDER BY s.user
    ON CONFLICT (id) DO NOTHING`);
}

export function stageKeywordUnquotedUpper(ids: string[]) {
  return query(sql`/* stageKeywordUnquotedUpper */
    INSERT INTO items (id)
    SELECT * FROM unnest(${ids}::uuid[]) AS s("user")
    ORDER BY s.USER
    ON CONFLICT (id) DO NOTHING`);
}

export function stageKeywordQuoted(ids: string[]) {
  return query(sql`/* stageKeywordQuoted */
    INSERT INTO items (id)
    SELECT * FROM unnest(${ids}::uuid[]) AS s("user")
    ORDER BY s."user"
    ON CONFLICT (id) DO NOTHING`);
}

export function stageKeywordBareQuoted(ids: string[]) {
  return query(sql`/* stageKeywordBareQuoted */
    INSERT INTO items (id)
    SELECT * FROM unnest(${ids}::uuid[]) AS s("user")
    ORDER BY "user"
    ON CONFLICT (id) DO NOTHING`);
}

export function stageKeywordExplicitSelect(ids: string[]) {
  return query(sql`/* stageKeywordExplicitSelect */
    INSERT INTO items (id)
    SELECT s.user FROM unnest(${ids}::uuid[]) AS s("user")
    ORDER BY s."user"
    ON CONFLICT (id) DO NOTHING`);
}
