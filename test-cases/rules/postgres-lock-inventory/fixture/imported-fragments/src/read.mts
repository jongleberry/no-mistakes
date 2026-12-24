import sql from "sql-template-strings";
import { query } from "@example/db";
import { grantedSql } from "./access.mts";

function visibleStatement(ownerId: string, itemId: string) {
  return sql`SELECT item.id FROM items item WHERE item.id = ${itemId} AND EXISTS (`
    .append(grantedSql({ ownerId, subjectId: sql`item.subject_id` }))
    .append(sql`)`);
}

export async function read(ownerId: string, itemId: string) {
  await query(visibleStatement(ownerId, itemId));
}

export async function readInline(ownerId: string, itemId: string) {
  await query(
    sql`SELECT item.id FROM items item WHERE item.id = ${itemId} AND EXISTS (`
      .append(grantedSql({ ownerId, subjectId: sql`item.subject_id` }))
      .append(sql`)`),
  );
}
