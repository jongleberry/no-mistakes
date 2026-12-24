import sql from "sql-template-strings";
import { query } from "@example/db";
import { grantedSql } from "./access.mts";

function targetStatement(ownerId: string, itemId: string) {
  return sql`SELECT item.id FROM items item WHERE item.id = ${itemId} AND EXISTS (`
    .append(grantedSql({ ownerId, subjectId: sql`item.subject_id` }))
    .append(sql` FOR SHARE OF member NOWAIT)`); // LOCK
}

export async function save(ownerId: string, itemId: string) {
  await query(targetStatement(ownerId, itemId));
}

export async function saveInline(ownerId: string, itemId: string) {
  await query(
    sql`SELECT item.id FROM items item WHERE item.id = ${itemId} AND EXISTS (`
      .append(grantedSql({ ownerId, subjectId: sql`item.subject_id` }))
      .append(sql` FOR SHARE OF member NOWAIT)`), // LOCK
  );
}
