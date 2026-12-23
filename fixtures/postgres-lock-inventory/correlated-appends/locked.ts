import { read } from "@example/db";
import sql from "sql-template-strings";

export async function readPage(
  parentId: string | undefined,
  after: { dueAt: string; id: string } | undefined,
  ids: string[] | undefined,
  limit: number,
) {
  const query = sql`SELECT id, due_at FROM widgets WHERE deleted_at IS NULL`;
  if (parentId) {
    query.append(sql` AND parent_id = ${parentId}::uuid`);
    if (after) query.append(sql` AND id > ${after.id}::uuid`);
  } else {
    query.append(sql` AND due_at < now()`);
    if (after)
      query.append(sql` AND (due_at, id) > (${after.dueAt}::timestamptz, ${after.id}::uuid)`);
  }
  if (ids !== undefined) query.append(sql` AND id = ANY(${ids}::uuid[])`);
  query.append(parentId ? " ORDER BY id" : " ORDER BY due_at, id");
  query.append(sql` LIMIT ${limit}`);
  query.append(parentId ? " FOR UPDATE" : "");
  return (await read(query)).rows;
}
